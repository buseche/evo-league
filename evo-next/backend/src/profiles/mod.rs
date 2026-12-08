//! Player profiles. The member view (`/players/{id}`, session required) carries only the username and stats;
//! everything personal is served under `/me/*` to the owner.
pub mod avatar;
pub mod countries;
pub mod input;
pub mod repo;
pub mod routes;
pub mod serial;
pub mod service;
pub mod six;
pub mod stats;
pub mod trophies;
pub mod views;

pub use routes::{me_router, public_router};
