//! cain: Nodes — the declared execution nodes of the cai family.
//!
//! A node is a declared place where a run may land: its kind, its zone, its
//! capacity and its health state are data here, recorded and consulted by the
//! cai order, never probed. This crate holds the registry of those
//! declarations only; it makes no contact with any machine.

pub mod model;
pub mod registry;

/// The crate version, as `Cargo.toml` declares it.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
