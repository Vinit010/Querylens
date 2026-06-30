//! Rule: flags repeated `col = x OR col = y OR col = z` chains that should
//! be `col IN (x, y, z)`.
//!
//! Why it matters: it's not always a hard performance problem (the planner
//! can sometimes transform OR-chains into IN internally), but it's harder to
//! read, harder to maintain, and in some databases/versions does prevent
//! certain index optimizations that IN gets for free. Worth flagging as a
//! readability + portability improvement even when the perf impact varies.

use std::collections::HashMap;

use sqlparser::ast::{BinaryOperator, Expr, Statement};

use super::expr_walk::extract_selection;
use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    let Some(selection) = extract_selection(stmt) else {
        return findings;
    };

    // An OR-chain can appear at the top level of the WHERE clause, or nested
    // inside an AND (e.g. `WHERE active = true AND (cat = 1 OR cat = 2 OR cat = 3)`).
    // So first walk the whole tree to find every node that is itself the root
    // of an OR-chain (i.e. an Or node whose parent isn't also an Or — to avoid
    // re-counting the same chain once per level of nesting), then run the
    // column-counting pass independently on each one.
    let mut column_hits: HashMap<String, usize> = HashMap::new();
    find_or_chain_roots(selection, false, &mut |root| {
        collect_or_equalities(root, &mut column_hits);
    });

    for (column, count) in column_hits {
        if count >= 2 {
            findings.push(Finding::new(
                "or-chain-should-be-in",
                Severity::Info,
                format!(
                    "Column `{}` is compared with OR `{}` times — could be simplified to IN (...).",
                    column, count
                ),
                format!(
                    "Replace `{} = x OR {} = y OR ...` with `{} IN (x, y, ...)`. \
                     Easier to read, easier to maintain, and lets the planner \
                     treat it as a single set-membership check.",
                    column, column, column
                ),
            ));
        }
    }

    findings
}

/// Walk the full expression tree looking for the topmost node of each
/// OR-chain (an `Or` binary op whose immediate parent is not also an `Or`),
/// and invoke `on_root` once per such node found. This lets an OR-chain
/// nested under AND/parentheses still be found, without double-counting a
/// chain once per level of its own nesting.
fn find_or_chain_roots<'a, F: FnMut(&'a Expr)>(expr: &'a Expr, parent_is_or: bool, on_root: &mut F) {
    match expr {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Or,
            right,
        } => {
            if !parent_is_or {
                on_root(expr);
            }
            // Still descend (rather than stop at the root) so a second,
            // unrelated OR-chain nested deeper (e.g. inside one side of this
            // chain via parens) can also be found independently. Passing
            // parent_is_or=true here means find_or_chain_roots on the
            // children won't re-fire on_root for nodes already covered by
            // this chain's own collect_or_equalities pass.
            find_or_chain_roots(left, true, on_root);
            find_or_chain_roots(right, true, on_root);
        }
        Expr::Nested(inner) => find_or_chain_roots(inner, false, on_root),
        Expr::BinaryOp { left, right, .. } => {
            find_or_chain_roots(left, false, on_root);
            find_or_chain_roots(right, false, on_root);
        }
        Expr::UnaryOp { expr, .. } => find_or_chain_roots(expr, false, on_root),
        _ => {}
    }
}

/// Recursively descend through OR nodes (and their parenthesized wrappers)
/// collecting `column = literal` comparisons, counting how many times each
/// column appears. Stops descending into AND — an OR-chain candidate has to
/// be a chain of ORs all the way down on the relevant branch.
fn collect_or_equalities(expr: &Expr, counts: &mut HashMap<String, usize>) {
    match expr {
        Expr::Nested(inner) => collect_or_equalities(inner, counts),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Or,
            right,
        } => {
            collect_or_equalities(left, counts);
            collect_or_equalities(right, counts);
        }
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        } => {
            // Only count simple `column = literal` or `literal = column` shapes.
            if let Some(col_name) = column_name(left).or_else(|| column_name(right)) {
                *counts.entry(col_name).or_insert(0) += 1;
            }
        }
        _ => {
            // Not part of an OR/Eq chain (e.g. nested AND) — don't descend
            // further on this branch, to avoid false positives across
            // unrelated conditions joined by AND.
        }
    }
}

fn column_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Identifier(ident) => Some(ident.value.clone()),
        Expr::CompoundIdentifier(parts) => {
            parts.last().map(|ident| ident.value.clone())
        }
        _ => None,
    }
}
