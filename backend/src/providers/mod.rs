//! Provider adaptors. Each lives in its own `src/providers/<id>/` module and
//! is listed once in [`registry`].

mod claude;

use crate::provider::Provider;

/// Every supported provider, in the default display order.
pub fn registry() -> Vec<Box<dyn Provider>> {
    vec![Box::new(claude::ClaudeProvider::from_system())]
}
