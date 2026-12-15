//! Shared infrastructure of the gateway.
//!
//! Only technical plumbing lives here, no domain knowledge: every bounded
//! context gets its connections from the one [`Database`] it is handed.

pub mod db;

pub use db::{DEFAULT_DATABASE_URL, Database, DatabaseError};
