//! observer-core: shared types, SQLite schema, and pricing for VibeObserver.
//!
//! No I/O happens here at module scope. All callers open their own connections
//! via `db::open_default()` or `db::open_at()`.

pub mod db;
pub mod events;
pub mod paths;
pub mod pricing;

pub use events::EventType;
