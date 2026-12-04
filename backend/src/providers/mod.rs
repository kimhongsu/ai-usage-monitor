//! Provider adaptors. Each lives in its own `src/providers/<id>/` module and
//! is listed once in [`registry`].

use crate::provider::Provider;

/// Every supported provider, in the default display order.
pub fn registry() -> Vec<Box<dyn Provider>> {
    Vec::new()
}
