//! `ai-usage-backend`: the AI Usage Monitor backend for the Plasma widget.
//!
//! Contract (docs/DESIGN.md, "Backend CLI"):
//!
//! - `poll [--provider <id>]... [--force] [--verbose]` always prints exactly
//!   one schema-2 JSON line on stdout and exits 0. Diagnostics go to stderr
//!   only with `--verbose`. Tokens are never printed or logged.
//! - `providers` prints the registered providers as a JSON array.
//! - Invalid arguments print usage on stderr and exit 2.

mod diag;
mod http;
mod output;
mod poll;
mod provider;
mod providers;
mod retry_after;
mod state;
#[cfg(test)]
mod testutil;

use std::process::ExitCode;

const USAGE: &str = "usage: ai-usage-backend poll [--provider <id>]... [--force] [--verbose]\n       ai-usage-backend providers";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Poll {
        /// Empty means every registered provider.
        providers: Vec<String>,
        force: bool,
        verbose: bool,
    },
    Providers,
}

/// Flags may come before or after the command, as with schema 1.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut command: Option<String> = None;
    let mut providers = Vec::new();
    let mut force = false;
    let mut verbose = false;
    let mut poll_flags = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--force" => (force, poll_flags) = (true, true),
            "--verbose" | "-v" => (verbose, poll_flags) = (true, true),
            "--provider" => {
                let id = args
                    .next()
                    .ok_or_else(|| format!("--provider needs an id\n{USAGE}"))?;
                providers.push(provider_id(&id)?);
                poll_flags = true;
            }
            "poll" | "providers" if command.is_none() => command = Some(arg),
            other => match other.strip_prefix("--provider=") {
                Some(id) => {
                    providers.push(provider_id(id)?);
                    poll_flags = true;
                }
                None => return Err(format!("unknown argument: {other}\n{USAGE}")),
            },
        }
    }
    match command.as_deref() {
        Some("poll") => Ok(Command::Poll {
            providers,
            force,
            verbose,
        }),
        Some(_) if !poll_flags => Ok(Command::Providers),
        Some(_) => Err(format!("`providers` takes no options\n{USAGE}")),
        None => Err(USAGE.to_string()),
    }
}

fn provider_id(id: &str) -> Result<String, String> {
    if id.is_empty() || id.starts_with('-') {
        return Err(format!("--provider needs an id\n{USAGE}"));
    }
    Ok(id.to_string())
}

fn main() -> ExitCode {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Poll {
            providers,
            force,
            verbose,
        } => {
            diag::set_enabled(verbose);
            let output = poll::poll(&poll::Env::from_system(), &providers, force);
            println!("{}", output::to_json_line(&output));
        }
        Command::Providers => {
            println!("{}", output::providers_json(&provider::registry()));
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Result<Command, String> {
        parse_args(values.iter().map(|value| value.to_string()))
    }

    fn poll(providers: &[&str], force: bool, verbose: bool) -> Result<Command, String> {
        Ok(Command::Poll {
            providers: providers.iter().map(|id| id.to_string()).collect(),
            force,
            verbose,
        })
    }

    #[test]
    fn parses_poll_flags_in_any_order() {
        assert_eq!(args(&["poll"]), poll(&[], false, false));
        assert_eq!(
            args(&["--verbose", "poll", "--force"]),
            poll(&[], true, true)
        );
        assert_eq!(
            args(&[
                "poll",
                "--provider",
                "codex",
                "--force",
                "--provider=claude"
            ]),
            poll(&["codex", "claude"], true, false)
        );
    }

    #[test]
    fn parses_the_providers_command() {
        assert_eq!(args(&["providers"]), Ok(Command::Providers));
        assert!(args(&["providers", "--force"]).is_err());
    }

    #[test]
    fn rejects_missing_or_unknown_commands() {
        assert!(args(&[]).is_err());
        assert!(args(&["status"]).is_err());
        assert!(args(&["poll", "poll"]).is_err());
        assert!(args(&["poll", "--bogus"]).is_err());
        assert!(args(&["providers", "poll"]).is_err());
        assert!(args(&["poll", "--provider"]).is_err());
        assert!(args(&["poll", "--provider", "--force"]).is_err());
        assert!(args(&["poll", "--provider="]).is_err());
    }
}
