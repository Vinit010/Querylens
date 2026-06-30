//! Rule: flags UPDATE/DELETE statements with no WHERE clause.
//!
//! Why it matters: this is the classic "oops, updated the whole table"
//! mistake. It's not just a performance issue — it's the single most
//! dangerous pattern this tool can catch, so it's always Critical.

use sqlparser::ast::Statement;

use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    match stmt {
        Statement::Update { selection, .. } => {
            if selection.is_none() {
                findings.push(Finding::new(
                    "missing-where-update",
                    Severity::Critical,
                    "UPDATE statement has no WHERE clause — this will update every row in the table.",
                    "Add a WHERE clause to limit which rows are affected, unless you really do intend \
                     to update every row (in which case, consider adding a comment saying so explicitly).",
                ));
            }
        }
        Statement::Delete(delete) => {
            if delete.selection.is_none() {
                findings.push(Finding::new(
                    "missing-where-delete",
                    Severity::Critical,
                    "DELETE statement has no WHERE clause — this will delete every row in the table.",
                    "Add a WHERE clause to limit which rows are deleted. If you intend to clear the \
                     whole table, TRUNCATE is usually faster and makes the intent unambiguous.",
                ));
            }
        }
        _ => {}
    }

    findings
}
