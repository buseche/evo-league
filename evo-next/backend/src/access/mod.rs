//! Role administration API: catalogue, assignments and (via `audit`) the audit trail.
pub mod input;
mod repo;
mod routes;
pub mod service;
pub mod views;

pub use routes::router;
