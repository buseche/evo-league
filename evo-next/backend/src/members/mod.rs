//! Member management: approval, rejection, bans and warnings over the legacy `weblm_players`
//! and `weblm_playerstatus` tables, plus the task that expires timed sanctions.
mod assemble;
mod input;
pub(crate) mod repo;
mod routes;
mod service;
pub mod views;

pub mod expiry;

pub use routes::router;
