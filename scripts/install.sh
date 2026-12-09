#!/usr/bin/env bash
# Build and install the AI Usage Monitor Plasma 6 applet.
#
#   scripts/install.sh               build backend, install it and the applet
#   scripts/install.sh --no-build    install without rebuilding the backend
#   scripts/install.sh --uninstall   remove the applet and the backend binary
set -euo pipefail

readonly APPLET_ID="io.github.kimhongsu.aiusagemonitor"
readonly BIN_NAME="ai-usage-backend"

# Names used by earlier versions. They are cleaned up on install and uninstall.
readonly LEGACY_APPLET_ID="ai.usagemonitor.claudecode"
readonly LEGACY_BIN_NAME="claude-usage-backend"
readonly LEGACY_STATE_NAME="claude-usage-monitor"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="${HOME}/.local/bin"
bin_path="${bin_dir}/${BIN_NAME}"
state_root="${XDG_STATE_HOME:-${HOME}/.local/state}"
state_dir="${state_root}/ai-usage-monitor"
legacy_bin_path="${bin_dir}/${LEGACY_BIN_NAME}"
legacy_state_dir="${state_root}/${LEGACY_STATE_NAME}"

usage() {
    cat <<EOF
Usage: $(basename "$0") [--no-build] [--uninstall] [-h|--help]

  (default)     Build the backend with cargo (release), install it to
                ${bin_path} and install or upgrade the
                Plasma applet ${APPLET_ID} with kpackagetool6.
                An applet or backend left by an earlier version
                (${LEGACY_APPLET_ID}, ${LEGACY_BIN_NAME}) is removed.
  --no-build    Skip the cargo build and install the existing release binary.
  --uninstall   Remove the applet and ${bin_path}.
                The state directory ${state_dir} is left in place.
EOF
}

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

require_kpackagetool() {
    command -v kpackagetool6 >/dev/null 2>&1 \
        || die "kpackagetool6 not found (install the KDE Frameworks 6 package tools)."
}

applet_installed() {
    kpackagetool6 --type Plasma/Applet --show "${1:-${APPLET_ID}}" >/dev/null 2>&1
}

# Earlier versions were installed as a Claude Code only applet. Remove that
# applet and its backend so only one copy stays on the system.
remove_legacy() {
    if applet_installed "${LEGACY_APPLET_ID}"; then
        log "Removing the previous applet ${LEGACY_APPLET_ID} (renamed to ${APPLET_ID})"
        log "Note: widgets of the old applet disappear from panels. Add \"AI Usage Monitor\" again."
        kpackagetool6 --type Plasma/Applet --remove "${LEGACY_APPLET_ID}"
    fi
    if [[ -e "${legacy_bin_path}" ]]; then
        log "Removing the previous backend ${legacy_bin_path} (renamed to ${BIN_NAME})"
        rm -f "${legacy_bin_path}"
    fi
    if [[ -d "${legacy_state_dir}" ]]; then
        log "Note: the previous state directory ${legacy_state_dir} is no longer used. You can delete it."
    fi
}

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

build_backend() {
    local cargo
    cargo="$(find_cargo)" || die "cargo not found. Install Rust with rustup (https://rustup.rs)."
    log "Building backend (release) with ${cargo}"
    "${cargo}" build --release --manifest-path "${repo_root}/backend/Cargo.toml"
}

install_backend() {
    local built="${repo_root}/backend/target/release/${BIN_NAME}"
    if [[ ! -x "${built}" ]]; then
        # --no-build without a release build: keep the backend that is already installed.
        if [[ -x "${bin_path}" ]]; then
            log "No release build at ${built}; keeping the installed backend ${bin_path}"
            return 0
        fi
        die "${built} not found and no backend is installed at ${bin_path}. Run without --no-build first."
    fi
    log "Installing backend to ${bin_path}"
    mkdir -p "${bin_dir}"
    # Copy then rename, so a running backend is never overwritten in place.
    install -m 0755 "${built}" "${bin_path}.new"
    mv -f "${bin_path}.new" "${bin_path}"
    case ":${PATH}:" in
        *":${bin_dir}:"*) ;;
        *) log "Note: ${bin_dir} is not in PATH. The applet does not need it, but the CLI does." ;;
    esac
}

install_applet() {
    if applet_installed; then
        log "Upgrading applet ${APPLET_ID}"
        kpackagetool6 --type Plasma/Applet --upgrade "${repo_root}/package"
    else
        log "Installing applet ${APPLET_ID}"
        kpackagetool6 --type Plasma/Applet --install "${repo_root}/package"
    fi
}

uninstall() {
    require_kpackagetool
    if applet_installed; then
        log "Removing applet ${APPLET_ID}"
        kpackagetool6 --type Plasma/Applet --remove "${APPLET_ID}"
    else
        log "Applet ${APPLET_ID} is not installed"
    fi
    if [[ -e "${bin_path}" ]]; then
        log "Removing ${bin_path}"
        rm -f "${bin_path}"
    fi
    remove_legacy
    log "Done. Cached state, if any, remains in ${state_dir}"
}

main() {
    local do_build=1 do_uninstall=0
    while (($# > 0)); do
        case "$1" in
            --no-build) do_build=0 ;;
            --uninstall) do_uninstall=1 ;;
            -h | --help) usage; exit 0 ;;
            *) usage >&2; die "unknown option: $1" ;;
        esac
        shift
    done

    if ((do_uninstall)); then
        uninstall
        return
    fi

    require_kpackagetool
    if ((do_build)); then
        build_backend
    fi
    install_backend
    remove_legacy
    install_applet

    log "Done. Add \"AI Usage Monitor\" to a panel via Add or Manage Widgets."
    log "After an upgrade, restart Plasma to load the new QML: systemctl --user restart plasma-plasmashell"
}

main "$@"
