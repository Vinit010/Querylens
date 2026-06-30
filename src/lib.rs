//! sql-analyzer library — the core SQL static analysis engine.
//!
//! This crate is consumed two ways:
//!   - `src/bin/cli.rs`     — the original command-line tool
//!   - `src/bin/server.rs`  — a web API serving the QueryLens SaaS frontend
//!
//! Both binaries call the same `analyzer::analyze()` function, so the
//! analysis logic only exists in one place.

pub mod analyzer;
pub mod report;
pub mod rules;
pub mod types;
