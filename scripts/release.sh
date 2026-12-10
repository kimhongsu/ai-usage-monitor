#!/usr/bin/env bash
# Build and publish a GitHub release of AI Usage Monitor.
#
#   scripts/release.sh 0.3.0               bump, test, build, tag and publish v0.3.0
#   scripts/release.sh 0.3.0 --dry-run     test, build and package only; change nothing
#   scripts/release.sh 0.3.0 --notes FILE  use FILE as the release notes
set -euo pipefail

readonly APPLET_ID="io.github.kimhongsu.aiusagemonitor"
readonly BIN_NAME="ai-usage-backend"
readonly MUSL_TARGET="x86_64-unknown-linux-musl"
readonly ASSET_BIN="${BIN_NAME}-x86_64-linux"
readonly ASSET_APPLET="${APPLET_ID}.plasmoid"
readonly REMOTE="origin"
readonly BRANCH="main"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cargo_toml="${repo_root}/backend/Cargo.toml"
cargo_lock="${repo_root}/backend/Cargo.lock"
metadata="${repo_root}/package/metadata.json"
version_files=("${cargo_toml}" "${cargo_lock}" "${metadata}")

usage() {
    cat <<EOF
Usage: $(basename "$0") <version> [--dry-run] [--notes FILE] [--yes] [-h|--help]

  <version>     Release version as MAJOR.MINOR.PATCH (for example 0.3.0).
                The tag is v<version>.

  Steps: set the version in backend/Cargo.toml, backend/Cargo.lock and
  package/metadata.json, run the backend tests, build a static backend
  (${MUSL_TARGET}), package the applet as ${ASSET_APPLET},
  write SHA256SUMS, then commit "release: <version>", push ${BRANCH}, push the
  annotated tag and create the GitHub release with the three files.
  The files stay in dist/v<version>/.

  --dry-run     Test, build and package with the current files only. No
                version change, commit, tag, push or release.
  --notes FILE  Release notes (Markdown). Default: generated from the commit
                subjects since the previous tag, with install steps.
  --yes         Do not ask before publishing.

  The C parts of ring are compiled with \$CC_${MUSL_TARGET//-/_}
  (default: clang). Needs cargo, rustup's ${MUSL_TARGET} target, clang, zip,
  unzip, sha256sum, file, git and an authenticated gh.
EOF
}

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

find_cargo() {
    if [[ -n "${CARGO:-}" ]]; then
        printf '%s\n' "${CARGO}"
    elif [[ -x "${HOME}/.cargo/bin/cargo" ]]; then
        printf '%s\n' "${HOME}/.cargo/bin/cargo"
    elif command -v cargo >/dev/null 2>&1; then
        command -v cargo
    else
        return 1
    fi
}

require_tools() {
    local tool
    for tool in git gh zip unzip sha256sum file "${musl_cc}"; do
        command -v "${tool}" >/dev/null 2>&1 || die "${tool} not found."
    done
    if command -v rustup >/dev/null 2>&1; then
        rustup target list --installed | grep -qx "${MUSL_TARGET}" \
            || die "Rust target ${MUSL_TARGET} is missing. Run: rustup target add ${MUSL_TARGET}"
    fi
}

current_version() {
    sed -n 's/^version = "\(.*\)"$/\1/p' "${cargo_toml}" | head -n 1
}

# Writes the version into the three files that carry it.
set_version() {
    local v="$1"
    sed -i "0,/^version = \".*\"\$/s//version = \"${v}\"/" "${cargo_toml}"
    sed -i "/^name = \"${BIN_NAME}\"\$/{n;s/^version = \".*\"\$/version = \"${v}\"/}" "${cargo_lock}"
    sed -i "s/\"Version\": \"[^\"]*\"/\"Version\": \"${v}\"/" "${metadata}"
    [[ "$(current_version)" == "${v}" ]] || die "could not set the version in ${cargo_toml}"
    grep -q "\"Version\": \"${v}\"" "${metadata}" || die "could not set the version in ${metadata}"
    grep -A1 "^name = \"${BIN_NAME}\"\$" "${cargo_lock}" | grep -qx "version = \"${v}\"" \
        || die "could not set the version in ${cargo_lock}"
}

# Before the release commit exists, a failure puts the version files back.
bumped=0
committed=0
restore_versions() {
    if ((bumped)) && ((!committed)); then
        git -C "${repo_root}" checkout -- "${version_files[@]}" 2>/dev/null || true
        printf '==> Restored the version files.\n' >&2
    fi
}

preflight() {
    if ! git -C "${repo_root}" diff --quiet || ! git -C "${repo_root}" diff --cached --quiet; then
        die "the working tree has changes. Commit or stash them first."
    fi
    local branch
    branch="$(git -C "${repo_root}" symbolic-ref --short HEAD 2>/dev/null || true)"
    [[ "${branch}" == "${BRANCH}" ]] || die "releases are made from ${BRANCH} (current: ${branch:-detached HEAD})."
    log "Fetching ${REMOTE}"
    git -C "${repo_root}" fetch --quiet --tags "${REMOTE}" "${BRANCH}"
    [[ "$(git -C "${repo_root}" rev-parse HEAD)" == "$(git -C "${repo_root}" rev-parse "${REMOTE}/${BRANCH}")" ]] \
        || die "${BRANCH} is not the same as ${REMOTE}/${BRANCH}. Pull or push first."
    if git -C "${repo_root}" rev-parse -q --verify "refs/tags/${tag}" >/dev/null \
        || [[ -n "$(git -C "${repo_root}" ls-remote --tags "${REMOTE}" "refs/tags/${tag}")" ]]; then
        die "tag ${tag} already exists."
    fi
    gh auth status >/dev/null 2>&1 || die "gh is not signed in. Run: gh auth login"
}

build_backend() {
    local cargo built kind
    cargo="$(find_cargo)" || die "cargo not found. Install Rust with rustup (https://rustup.rs)."
    log "Running backend tests"
    "${cargo}" test --quiet --manifest-path "${cargo_toml}"
    log "Building static backend (${MUSL_TARGET}, C compiler ${musl_cc})"
    env "CC_${MUSL_TARGET//-/_}=${musl_cc}" \
        "${cargo}" build --release --target "${MUSL_TARGET}" --manifest-path "${cargo_toml}"
    built="${repo_root}/backend/target/${MUSL_TARGET}/release/${BIN_NAME}"
    [[ -x "${built}" ]] || die "${built} was not built."
    kind="$(file -b "${built}")"
    [[ "${kind}" == *"statically linked"* || "${kind}" == *"static-pie linked"* ]] \
        || die "the backend is not statically linked: ${kind}"
    backend_bin="${built}"
}

package() {
    local expected="$1" packed
    rm -rf "${dist_dir}"
    mkdir -p "${dist_dir}"
    install -m 0755 "${backend_bin}" "${dist_dir}/${ASSET_BIN}"
    (cd "${repo_root}/package" && zip -qr -X "${dist_dir}/${ASSET_APPLET}" metadata.json contents)
    packed="$(unzip -p "${dist_dir}/${ASSET_APPLET}" metadata.json | sed -n 's/.*"Version": "\([^"]*\)".*/\1/p')"
    [[ "${packed}" == "${expected}" ]] || die "the applet package says version ${packed}, expected ${expected}."
    (cd "${dist_dir}" && sha256sum "${ASSET_BIN}" "${ASSET_APPLET}" >SHA256SUMS)
    log "Packaged in ${dist_dir}"
}

# Default notes: commit subjects since the previous tag, install steps, files.
write_notes() {
    local slug="$1" prev="$2" range changes
    range="${prev:+${prev}..}HEAD"
    changes="$(git -C "${repo_root}" log --no-merges --format='- %s' "${range}" | grep -v '^- release: ' || true)"
    printf '![Widget on a dark panel](https://raw.githubusercontent.com/%s/%s/docs/images/panel-dark.png)\n\n' "${slug}" "${tag}"
    printf '## Changes\n\n%s\n' "${changes:-- No changes besides the version number.}"
    if [[ -n "${prev}" ]] && git -C "${repo_root}" diff --quiet "${prev}" HEAD -- backend \
        ':(exclude)backend/Cargo.toml' ':(exclude)backend/Cargo.lock'; then
        printf '\nThe backend is unchanged since %s apart from its version number.\n' "${prev}"
    fi
    cat <<EOF

## Install or update

\`\`\`bash
install -Dm755 ${ASSET_BIN} ~/.local/bin/${BIN_NAME}
kpackagetool6 --type Plasma/Applet --upgrade ${ASSET_APPLET}   # --install on a first install
systemctl --user restart plasma-plasmashell
\`\`\`

## Files

| File | Contents |
|---|---|
| \`${ASSET_BIN}\` | Backend, statically linked (musl), x86_64 Linux |
| \`${ASSET_APPLET}\` | Plasma 6 applet package |
| \`SHA256SUMS\` | Checksums (\`sha256sum -c SHA256SUMS\`) |
EOF
    if [[ -n "${prev}" ]]; then
        printf '\n**Full changelog:** https://github.com/%s/compare/%s...%s\n' "${slug}" "${prev}" "${tag}"
    fi
}

confirm() {
    ((assume_yes)) && return 0
    [[ -t 0 ]] || die "not a terminal; pass --yes to publish without asking."
    local answer
    read -r -p "Publish ${tag} to GitHub (commit, push ${BRANCH}, tag, release)? [y/N] " answer
    [[ "${answer}" == [yY] || "${answer}" == [yY][eE][sS] ]] || die "cancelled. The files are in ${dist_dir}."
}

publish() {
    local slug="$1" check
    if ((bumped)); then
        git -C "${repo_root}" add -- "${version_files[@]}"
        git -C "${repo_root}" commit --quiet -m "release: ${version}"
        committed=1
        log "Committed release: ${version}"
    fi
    log "Pushing ${BRANCH} and ${tag}"
    git -C "${repo_root}" push --quiet "${REMOTE}" "${BRANCH}"
    git -C "${repo_root}" tag -a "${tag}" -m "AI Usage Monitor ${version}"
    git -C "${repo_root}" push --quiet "${REMOTE}" "${tag}"
    log "Creating the GitHub release"
    gh release create "${tag}" --repo "${slug}" --verify-tag --title "${tag}" --notes-file "${notes_path}" \
        "${dist_dir}/${ASSET_BIN}" "${dist_dir}/${ASSET_APPLET}" "${dist_dir}/SHA256SUMS" \
        || die "the release was not created. The tag is pushed; retry with: gh release create ${tag} --notes-file ${notes_path} ${dist_dir}/*"
    check="$(mktemp -d)"
    gh release download "${tag}" --repo "${slug}" --dir "${check}"
    (cd "${check}" && sha256sum --quiet -c SHA256SUMS) || die "the uploaded files do not match SHA256SUMS (${check})."
    rm -rf "${check}"
    log "Uploaded files match SHA256SUMS"
}

main() {
    version=""
    dry_run=0
    assume_yes=0
    local notes_file=""
    while (($# > 0)); do
        case "$1" in
            --dry-run) dry_run=1 ;;
            --yes) assume_yes=1 ;;
            --notes)
                [[ $# -ge 2 ]] || die "--notes needs a file."
                notes_file="$2"
                shift
                ;;
            -h | --help) usage; exit 0 ;;
            -*) usage >&2; die "unknown option: $1" ;;
            *)
                [[ -z "${version}" ]] || die "only one version can be given."
                version="${1#v}"
                ;;
        esac
        shift
    done
    [[ -n "${version}" ]] || { usage >&2; die "give the version to release."; }
    [[ "${version}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "version must be MAJOR.MINOR.PATCH, got ${version}."
    [[ -z "${notes_file}" || -r "${notes_file}" ]] || die "cannot read ${notes_file}."

    tag="v${version}"
    musl_cc="${CC_x86_64_unknown_linux_musl:-clang}"
    dist_dir="${repo_root}/dist/${tag}"
    notes_path="${dist_dir}/notes.md"
    require_tools

    local slug prev expected
    if ((dry_run)); then
        log "Dry run: nothing is changed, committed or published"
    else
        preflight
    fi
    slug="$(gh repo view --json nameWithOwner -q .nameWithOwner 2>/dev/null || true)"
    [[ -n "${slug}" ]] || slug="kimhongsu/ai-usage-monitor"
    prev="$(git -C "${repo_root}" describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)"

    trap restore_versions EXIT
    expected="$(current_version)"
    if ((!dry_run)) && [[ "${expected}" != "${version}" ]]; then
        log "Setting the version ${expected} -> ${version}"
        bumped=1
        set_version "${version}"
        expected="${version}"
    fi

    build_backend
    package "${expected}"
    if [[ -n "${notes_file}" ]]; then
        cp "${notes_file}" "${notes_path}"
    else
        write_notes "${slug}" "${prev}" >"${notes_path}"
    fi
    log "Release notes: ${notes_path}"

    if ((dry_run)); then
        log "Dry run done. Files (version ${expected}) are in ${dist_dir}"
        return
    fi
    confirm
    publish "${slug}"
    log "Released ${tag}: https://github.com/${slug}/releases/tag/${tag}"
}

main "$@"
