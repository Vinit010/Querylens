//! Rule: flags LIKE patterns with a leading wildcard, e.g. LIKE '%foo'.
//!
//! Why it matters: a B-tree index on the column can't be used when the
//! pattern starts with a wildcard, because the index is sorted left-to-right
//! and a leading `%` means "match anything before this point" — there's no
//! prefix to seek to. The query falls back to a full scan.

use sqlparser::ast::{Expr, Statement, Value};

use super::expr_walk::{extract_selection, walk_expr};
use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    let Some(selection) = extract_selection(stmt) else {
        return findings;
    };

    walk_expr(selection, &mut |expr| {
        if let Expr::Like { pattern, negated, .. } | Expr::ILike { pattern, negated, .. } = expr {
            if let Expr::Value(Value::SingleQuotedString(s)) = pattern.as_ref() {
                if s.starts_with('%') || s.starts_with('_') {
                    let negated_note = if *negated { "NOT " } else { "" };
                    findings.push(Finding::new(
                        "like-leading-wildcard",
                        Severity::Warning,
                        format!(
                            "{}LIKE pattern '{}' starts with a wildcard, which prevents standard index usage.",
                            negated_note, s
                        ),
                        "If this column is indexed, a leading wildcard forces a full table/index scan. \
                         Consider a trigram index (pg_trgm in Postgres) if you need substring search, \
                         or restructure the query to search from the start of the string instead.",
                    ));
                }
            }
        }
    });

    findings
}
