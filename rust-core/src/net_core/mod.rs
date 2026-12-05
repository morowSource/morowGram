//! net_core: DNS codec + DoH/DoT transports + caching resolver.

pub mod dns;
pub mod doh;
pub mod dot;
pub mod resolver;

#[cfg(feature = "net")]
pub mod transports;

pub use resolver::{ResolveError, Resolver, Transport};
