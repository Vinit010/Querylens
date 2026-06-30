//! Shared helpers for walking SQL expressions. Several rules need to recurse
//! through a WHERE clause's expression tree (which can be arbitrarily nested
//! via AND/OR/parentheses), so this centralizes that traversal instead of
//! duplicating it in every rule.

use sqlparser::ast::{Expr, SetExpr, Statement};

/// Extract the WHERE clause expression from any statement that has one,
/// regardless of whether it's a SELECT, UPDATE, or DELETE.
pub fn extract_selection(stmt: &Statement) -> Option<&Expr> {
    match stmt {
        Statement::Query(query) => {
            if let SetExpr::Select(select) = query.body.as_ref() {
                select.selection.as_ref()
            } else {
                None
            }
        }
        Statement::Update { selection, .. } => selection.as_ref(),
        Statement::Delete(delete) => delete.selection.as_ref(),
        _ => None,
    }
}

/// Walk an expression tree, calling `visit` on every node. Used by rules
/// that need to find specific patterns anywhere in a WHERE clause, not just
/// at the top level (e.g. inside nested AND/OR/parens).
pub fn walk_expr<'a, F: FnMut(&'a Expr)>(expr: &'a Expr, visit: &mut F) {
    visit(expr);

    match expr {
        Expr::BinaryOp { left, right, .. } => {
            walk_expr(left, visit);
            walk_expr(right, visit);
        }
        Expr::UnaryOp { expr, .. } => walk_expr(expr, visit),
        Expr::Nested(inner) => walk_expr(inner, visit),
        Expr::IsNull(inner) | Expr::IsNotNull(inner) => walk_expr(inner, visit),
        Expr::InList { expr, .. } => walk_expr(expr, visit),
        Expr::Between {
            expr, low, high, ..
        } => {
            walk_expr(expr, visit);
            walk_expr(low, visit);
            walk_expr(high, visit);
        }
        Expr::Like { expr, pattern, .. } | Expr::ILike { expr, pattern, .. } => {
            walk_expr(expr, visit);
            walk_expr(pattern, visit);
        }
        _ => {}
    }
}
