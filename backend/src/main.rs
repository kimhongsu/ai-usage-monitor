//! `ai-usage-backend`: the AI Usage Monitor backend for the Plasma widget.
//!
//! Contract (docs/DESIGN.md, "Backend CLI"): `poll [--force] [--verbose]`
//! always prints exactly one JSON line on stdout and exits 0. Diagnostics go
//! to stderr only with `--verbose`. Tokens are never printed or logged.

mod cli;
mod credentials;
mod diag;
mod error;
mod fetch;
mod http;
mod output;
mod poll;
mod provider;
mod providers;
mod retry_after;
mod state;
#[cfg(test)]
mod testutil;
mod usage;

use std::process::ExitCode;

#[derive(Debug, PartialEq, Eq)]
struct Args {
    force: bool,
    verbose: bool,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut command = None;
    let mut parsed = Args {
        force: false,
        verbose: false,
    };
    for arg in args {
        match arg.as_str() {
            "--force" => parsed.force = true,
            "--verbose" | "-v" => parsed.verbose = true,
            "poll" if command.is_none() => command = Some(arg),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    match command {
        Some(_) => Ok(parsed),
        None => Err("usage: ai-usage-backend poll [--force] [--verbose]".into()),
    }
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    diag::set_enabled(args.verbose);
    let output = poll::poll(&poll::Env::from_system(), args.force);
    println!("{}", output::to_json_line(&output));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Result<Args, String> {
        parse_args(values.iter().map(|value| value.to_string()))
    }

    #[test]
    fn parses_poll_flags_in_any_order() {
        assert_eq!(
            args(&["poll"]),
            Ok(Args {
                force: false,
                verbose: false
            })
        );
        assert_eq!(
            args(&["--verbose", "poll", "--force"]),
            Ok(Args {
                force: true,
                verbose: true
            })
        );
    }

    #[test]
    fn rejects_missing_or_unknown_commands() {
        assert!(args(&[]).is_err());
        assert!(args(&["status"]).is_err());
        assert!(args(&["poll", "poll"]).is_err());
        assert!(args(&["poll", "--bogus"]).is_err());
    }
}
