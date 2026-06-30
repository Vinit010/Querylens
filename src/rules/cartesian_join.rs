//! Rule: flags comma-style joins (`FROM a, b`) where there's no WHERE
//! clause linking the tables together — a classic accidental cartesian
//! product (every row of `a` paired with every row of `b`).
//!
//! This is intentionally conservative: it only fires when there are 2+
//! tables in the FROM list via comma syntax AND there's no WHERE clause at
//! all. If there's a WHERE clause we can't easily prove it doesn't link the
//! tables (that needs real join-graph analysis), so we stay quiet rather
//! than risk false positives — better to under-flag here than cry wolf.

use sqlparser::ast::{SetExpr, Statement};

use crate::types::{Finding, Severity};

pub fn check(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();

    if let Statement::Query(query) = stmt {
        if let SetExpr::Select(select) = query.body.as_ref() {
            // select.from is a Vec<TableWithJoins>. Comma-joins show up as
            // multiple entries in this Vec (one per comma-separated table),
            // as opposed to explicit JOIN syntax which nests inside a single
            // TableWithJoins' `joins` field.
            let comma_joined_tables = select.from.len();

            if comma_joined_tables >= 2 && select.selection.is_none() {
                findings.push(Finding::new(
                    "cartesian-join",
                    Severity::Critical,
                    format!(
                        "{} tables joined with comma syntax and no WHERE clause linking them — \
                         this produces a cartesian product (every row × every row).",
                        comma_joined_tables
                    ),
                    "Add a WHERE clause that joins the tables on a shared key (e.g. `WHERE a.id = b.a_id`), \
                     or better, rewrite using explicit JOIN ... ON syntax so the relationship is unambiguous.",
                ));
            }
        }
    }

    findings
}
