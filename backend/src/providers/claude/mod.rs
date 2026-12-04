//! Claude Code adaptor: OAuth credentials from `~/.claude/.credentials.json`,
//! token renewal through the Claude CLI, the `/api/oauth/usage` endpoint with
//! the Messages API header fallback, and parsing of both.

mod api;
mod cli;
mod credentials;
mod error;
mod usage;

use std::path::{Path, PathBuf};

use crate::provider::{FetchContext, Provider, ProviderError, UsageData};
use api::Api;
use error::ClaudeError;

pub struct ClaudeProvider {
    credentials_path: Option<PathBuf>,
    api: Api,
    /// Asks the Claude CLI to renew the token for this config directory.
    refresh_token: Box<dyn Fn(&Path) -> bool>,
}

impl ClaudeProvider {
    pub fn from_system() -> Self {
        Self {
            credentials_path: credentials::credentials_path(),
            api: Api::new(),
            refresh_token: Box::new(cli::refresh_token),
        }
    }

    fn fetch_usage(&self, ctx: &FetchContext) -> Result<UsageData, ClaudeError> {
        let path = self
            .credentials_path
            .as_deref()
            .ok_or(ClaudeError::NoCredentials)?;
        let credentials = credentials::read(path).ok_or(ClaudeError::NoCredentials)?;
        let credentials = credentials::refresh_with(
            credentials,
            || {
                if let Some(dir) = path.parent() {
                    (self.refresh_token)(dir);
                }
            },
            || credentials::read(path),
        )?;
        let usage = self.api.fetch_usage(ctx, &credentials.access_token)?;
        Ok(usage.into_usage_data(self.source()))
    }
}

impl Provider for ClaudeProvider {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn source(&self) -> Option<String> {
        self.credentials_path
            .as_ref()
            .map(|path| path.display().to_string())
    }

    fn fetch(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError> {
        self.fetch_usage(ctx).map_err(ProviderError::from)
    }
}

#[cfg(test)]
mod tests;
