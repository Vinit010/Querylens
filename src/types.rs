//! Core types shared across the analyzer: severity levels, findings, and
//! the final report structure that gets printed or exported.
//!
//! These derive `serde::Serialize` so the web server (src/bin/server.rs)
//! can return them directly as JSON — the CLI doesn't need this, but it's
//! harmless there (no extra runtime cost unless .json() is actually called).

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Severity::Info => "INFO",
            Severity::Warning => "WARN",
            Severity::Critical => "CRITICAL",
        };
        write!(f, "{}", s)
    }
}

/// A single issue found in a query, produced by one of the rules.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule_id: &'static str,
    pub severity: Severity,
    pub message: String,
    pub suggestion: String,
    /// 1-based line number within the analyzed query, if known.
    /// Not populated by any rule yet — reserved for when rules report
    /// the specific line within a multi-line query, rather than just
    /// flagging the query as a whole.
    pub line: Option<usize>,
}

impl Finding {
    pub fn new(
        rule_id: &'static str,
        severity: Severity,
        message: impl Into<String>,
        suggestion: impl Into<String>,
    ) -> Self {
        Finding {
            rule_id,
            severity,
            message: message.into(),
            suggestion: suggestion.into(),
            line: None,
        }
    }

    pub fn with_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }
}

/// All findings for a single query, plus the original query text for context.
#[derive(Debug, Clone, Serialize)]
pub struct QueryReport {
    pub query_index: usize,
    pub raw_sql: String,
    pub findings: Vec<Finding>,
    /// Set if the query failed to parse at all (still reported, not a crash).
    pub parse_error: Option<String>,
}

impl QueryReport {
    pub fn worst_severity(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }

    pub fn is_clean(&self) -> bool {
        self.findings.is_empty() && self.parse_error.is_none()
    }
}

/// The full result for an entire input file (which may contain many queries).
#[derive(Debug, Serialize)]
pub struct AnalysisReport {
    pub source_name: String,
    pub queries: Vec<QueryReport>,
}

impl AnalysisReport {
    pub fn total_findings(&self) -> usize {
        self.queries.iter().map(|q| q.findings.len()).sum()
    }

    pub fn has_critical(&self) -> bool {
        self.queries
            .iter()
            .any(|q| q.worst_severity() == Some(Severity::Critical))
    }
}
