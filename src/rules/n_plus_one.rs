//! Rule: flags the N+1 query pattern — the same query shape repeated many
//! times in a batch, differing only by a literal value (almost always a
//! primary key looked up in a loop instead of with a single IN/JOIN query).
//!
//! Unlike the other rules, this one operates across the whole batch of
//! queries rather than a single statement, since N+1 is a pattern you only
//! see by comparing queries to each other.

use std::collections::HashMap;

use sqlparser::ast::{Expr, SetExpr, Statement, Value};

use crate::types::{Finding, Severity};

/// How many structurally-identical queries (varying only by literals) it
/// takes before we consider it a likely N+1 pattern rather than coincidence.
const N_PLUS_ONE_THRESHOLD: usize = 3;

/// Normalize a query to a "shape" by replacing every literal value with a
/// placeholder, then rendering it back to a string. Two queries that are
/// identical except for which literal they filter on will produce the same
/// shape string.
fn shape_of(stmt: &Statement) -> Option<String> {
    let mut cloned = stmt.clone();
    blank_literals_in_statement(&mut cloned);
    Some(cloned.to_string())
}

fn blank_literals_in_statement(stmt: &mut Statement) {
    if let Statement::Query(query) = stmt {
        if let SetExpr::Select(select) = query.body.as_mut() {
            if let Some(selection) = select.selection.as_mut() {
                blank_literals_in_expr(selection);
            }
        }
    }
}

fn blank_literals_in_expr(expr: &mut Expr) {
    match expr {
        Expr::Value(v) => {
            *v = Value::Placeholder("?".to_string());
        }
        Expr::BinaryOp { left, right, .. } => {
            blank_literals_in_expr(left);
            blank_literals_in_expr(right);
        }
        Expr::UnaryOp { expr, .. } => blank_literals_in_expr(expr),
        Expr::Nested(inner) => blank_literals_in_expr(inner),
        Expr::InList { expr, list, .. } => {
            blank_literals_in_expr(expr);
            for item in list {
                blank_literals_in_expr(item);
            }
        }
        Expr::Between {
            expr, low, high, ..
        } => {
            blank_literals_in_expr(expr);
            blank_literals_in_expr(low);
            blank_literals_in_expr(high);
        }
        _ => {}
    }
}

pub fn check_batch(statements: &[Statement]) -> Vec<(usize, Finding)> {
    let mut shape_groups: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, stmt) in statements.iter().enumerate() {
        // Only meaningful for read queries — N+1 almost always shows up as
        // repeated SELECTs in a loop.
        if matches!(stmt, Statement::Query(_)) {
            if let Some(shape) = shape_of(stmt) {
                shape_groups.entry(shape).or_default().push(idx);
            }
        }
    }

    let mut results = Vec::new();
    for indices in shape_groups.values() {
        if indices.len() >= N_PLUS_ONE_THRESHOLD {
            let finding = Finding::new(
                "n-plus-one",
                Severity::Critical,
                format!(
                    "Found {} queries with the same shape, differing only by literal values — \
                     this looks like an N+1 query pattern (e.g. fetching related rows one at a time in a loop).",
                    indices.len()
                ),
                "Replace the repeated single-row lookups with one batched query: use `WHERE id IN (...)` \
                 to fetch all the rows at once, or restructure with a JOIN so the database does it in one pass. \
                 In an ORM, this usually means adding eager loading (e.g. select_related/prefetch_related in \
                 Django, joinedload in SQLAlchemy) instead of accessing a relation inside a loop.",
            );
            // Attach the finding to the first query in the group, since that's
            // representative of the pattern.
            results.push((indices[0], finding));
        }
    }

    results
}
