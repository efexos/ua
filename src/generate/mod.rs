//! User-Agent, Client Hints, and RFC 9110 product string generation.

pub mod app;
#[cfg(feature = "client-hints")]
pub mod client_hints;
pub mod ua;
