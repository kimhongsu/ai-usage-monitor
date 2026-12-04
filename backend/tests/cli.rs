//! End-to-end checks of the binary's stdout/exit-code contract, without network.

use std::process::Command;

fn temp_root(name: &str) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("ai-usage-backend-it-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn poll_without_credentials_prints_one_json_line_and_exits_zero() {
    let root = temp_root("nocreds");
    for args in [&["poll"][..], &["poll", "--force"], &["poll", "--verbose"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_ai-usage-backend"))
            .args(args)
            .env("HOME", &root)
            .env("CLAUDE_CONFIG_DIR", root.join("claude"))
            .env("CODEX_HOME", root.join("codex"))
            .env("XDG_STATE_HOME", root.join("state"))
            .env("PATH", "/nonexistent")
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 1, "{stdout}");
        let json: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert_eq!(json["schema"], 2);
        assert!(json["now"].is_i64());
        assert_eq!(json["providers"].as_array().unwrap().len(), 2);
        let codex = &json["providers"][1];
        assert_eq!(codex["id"], "codex");
        assert_eq!(codex["error"]["kind"], "no_credentials");
        assert_eq!(
            codex["source"],
            root.join("codex/auth.json").display().to_string()
        );
        let json = &json["providers"][0];
        assert_eq!(json["id"], "claude");
        assert_eq!(json["name"], "Claude Code");
        assert_eq!(json["ok"], false);
        assert_eq!(json["error"]["kind"], "no_credentials");
        assert_eq!(json["session"]["available"], false);
        assert_eq!(json["weekly"]["available"], false);
        assert_eq!(
            json["source"],
            root.join("claude/.credentials.json").display().to_string()
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(stderr.is_empty(), !args.contains(&"--verbose"), "{stderr}");
    }
    assert!(
        root.join("state/ai-usage-monitor/providers/claude.json")
            .is_file()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn unknown_commands_print_usage_and_fail() {
    let output = Command::new(env!("CARGO_BIN_EXE_ai-usage-backend"))
        .arg("bogus")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn providers_lists_the_registered_providers() {
    let output = Command::new(env!("CARGO_BIN_EXE_ai-usage-backend"))
        .arg("providers")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        "[{\"id\":\"claude\",\"name\":\"Claude Code\"},{\"id\":\"codex\",\"name\":\"Codex\"}]\n"
    );
}

#[test]
fn requested_providers_keep_their_order_and_unknown_ids_are_reported() {
    let root = temp_root("unknown");
    let output = Command::new(env!("CARGO_BIN_EXE_ai-usage-backend"))
        .args(["poll", "--provider", "bogus", "--provider=claude"])
        .env("HOME", &root)
        .env("CLAUDE_CONFIG_DIR", root.join("claude"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("PATH", "/nonexistent")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["schema"], 2);
    assert_eq!(json["providers"][0]["id"], "bogus");
    assert_eq!(json["providers"][0]["error"]["kind"], "unknown_provider");
    assert_eq!(json["providers"][1]["id"], "claude");
    assert_eq!(json["providers"][1]["error"]["kind"], "no_credentials");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn invalid_provider_arguments_fail() {
    for args in [&["poll", "--provider"][..], &["providers", "--force"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_ai-usage-backend"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}
