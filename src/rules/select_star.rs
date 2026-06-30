//! Rule: flags `SELECT *` (or `SELECT table.*`) instead of explicit columns.
//!
//! Why it matters: pulling every column means more bytes over the wire, more
//! work deserializing in the app, and the query breaks silently if someone
//! adds a column later that the application doesn't expect.

use sqlparser::ast::{SelectItem, SetExpr, Statement};

use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    if let Statement::Query(query) = stmt {
        if let SetExpr::Select(select) = query.body.as_ref() {
            for item in &select.projection {
                match item {
                    SelectItem::Wildcard(_) => {
                        findings.push(Finding::new(
                            "select-star",
                            Severity::Warning,
                            "Query uses SELECT * instead of explicit columns.",
                            "List only the columns you actually need. This reduces data transfer, \
                             makes the query resilient to schema changes, and often lets the planner \
                             use a covering index instead of hitting the full row.",
                        ));
                    }
                    SelectItem::QualifiedWildcard(_, _) => {
                        findings.push(Finding::new(
                            "select-star",
                            Severity::Warning,
                            "Query uses table.* instead of explicit columns.",
                            "Same issue as SELECT * — list the specific columns you need from this table.",
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    findings
}
