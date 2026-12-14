//! Team emblems imported from football-logos.cc for the web UI. Matching and review are
//! admin-driven; the fetching is behind a trait so nothing in tests touches the network.
pub mod fetch;
pub mod index;
pub mod input;
pub mod matching;
pub mod repo;
pub mod routes;
pub mod runtime;
pub mod service;
pub mod url;
pub mod views;

pub use routes::{admin_router, public_router};
pub use runtime::EmblemRuntime;
