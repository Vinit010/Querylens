//! Rule: flags SELECT queries with no LIMIT and no WHERE clause at all.
//!
//! This is deliberately conservative — a SELECT with a WHERE clause might
//! legitimately return a small result set, so we only flag the combination
//! of "no WHERE AND no LIMIT", which is the shape most likely to be an
//! accidental full-table scan with an unbounded result set (e.g. forgotten
//! pagination).

use sqlparser::ast::{SetExpr, Statement};

use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    if let Statement::Query(query) = stmt {
        if let SetExpr::Select(select) = query.body.as_ref() {
            let has_where = select.selection.is_some();
            let has_limit = query.limit.is_some();

            if !has_where && !has_limit {
                findings.push(Finding::new(
                    "missing-limit",
                    Severity::Info,
                    "SELECT has no WHERE clause and no LIMIT — this will fetch every row in the table.",
                    "If this is meant to return a bounded result set (e.g. for pagination or a preview), \
                     add a LIMIT. If you genuinely need every row, this is fine, but worth confirming \
                     the table won't grow large enough to make that expensive.",
                ));
            }
        }
    }

    findings
}
