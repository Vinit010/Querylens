//! Rule: flags function calls wrapped around a column directly in a WHERE
//! comparison, e.g. `WHERE LOWER(email) = 'x'` or `WHERE DATE(created_at) = ...`.
//!
//! Why it matters: a standard index on `email` can't be used to satisfy
//! `LOWER(email) = ...`, because the index stores the raw values, not the
//! lowercased ones. Postgres would need a functional index (`CREATE INDEX ON
//! t (LOWER(email))`) for this to be fast — and most schemas don't have one.
//!
//! We only flag this when the function's argument is a bare column reference
//! (an Identifier or CompoundIdentifier) — calling a function on a literal
//! (`WHERE x = UPPER('abc')`) or on `*` (`COUNT(*) = 5`) isn't an indexing
//! problem, so those are deliberately left alone.

use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Statement,
};

use super::expr_walk::{extract_selection, walk_expr};
use crate::types::{Finding, Severity};

const COMPARISON_OPS: &[BinaryOperator] = &[
    BinaryOperator::Eq,
    BinaryOperator::NotEq,
    BinaryOperator::Lt,
    BinaryOperator::Gt,
    BinaryOperator::LtEq,
    BinaryOperator::GtEq,
];

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    let Some(selection) = extract_selection(stmt) else {
        return findings;
    };

    walk_expr(selection, &mut |expr| {
        if let Expr::BinaryOp { left, op, right } = expr {
            if COMPARISON_OPS.contains(op) {
                check_side(left, &mut findings);
                check_side(right, &mut findings);
            }
        }
    });

    findings
}

fn check_side(side: &Expr, findings: &mut Vec<Finding>) {
    let Expr::Function(func) = side else {
        return;
    };

    if !wraps_a_bare_column(func) {
        return;
    }

    let func_name = func
        .name
        .0
        .last()
        .map(|ident| ident.value.clone())
        .unwrap_or_default();

    findings.push(Finding::new(
        "function-on-indexed-column",
        Severity::Warning,
        format!(
            "Comparison wraps a function ({}) around a column in WHERE.",
            func_name
        ),
        format!(
            "A standard index on this column can't be used when it's wrapped in {}(...). \
             Either create a functional/expression index matching this exact expression, \
             or restructure the query to compare against a transformed literal instead \
             (e.g. compare a date range instead of DATE(column) = '...').",
            func_name
        ),
    ));
}

/// True only if the function call has exactly one argument and that argument
/// is a bare column reference (not a literal, not `*`, not an expression).
fn wraps_a_bare_column(func: &sqlparser::ast::Function) -> bool {
    let FunctionArguments::List(arg_list) = &func.args else {
        // Other FunctionArguments variants (None, Subquery) never apply here —
        // a bare column argument always parses as a List with one entry.
        return false;
    };

    if arg_list.args.len() != 1 {
        return false;
    }

    matches!(
        &arg_list.args[0],
        FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Identifier(_)))
            | FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::CompoundIdentifier(_)))
    )
}

