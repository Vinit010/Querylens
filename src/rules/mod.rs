//! All individual SQL anti-pattern rules live here, one file per rule.
//! Each single-statement rule exposes a `check(stmt: &Statement) -> Vec<Finding>`
//! function. The batch-level N+1 rule is separate since it needs to see
//! every query at once rather than one at a time.

pub mod cartesian_join;
pub mod expr_walk;
pub mod function_on_column;
pub mod like_wildcard;
pub mod missing_limit;
pub mod missing_where;
pub mod n_plus_one;
pub mod or_chain;
pub mod select_star;

use sqlparser::ast::Statement;

use crate::types::Finding;

/// Run every single-statement rule against one parsed statement and combine
/// their findings. Adding a new rule means: write the rule module, then add
/// one line here.
pub fn run_all(stmt: &Statement) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(select_star::check(stmt));
    findings.extend(missing_where::check(stmt));
    findings.extend(like_wildcard::check(stmt));
    findings.extend(function_on_column::check(stmt));
    findings.extend(or_chain::check(stmt));
    findings.extend(missing_limit::check(stmt));
    findings.extend(cartesian_join::check(stmt));
    findings
}
