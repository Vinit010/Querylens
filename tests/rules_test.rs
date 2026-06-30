//! Integration tests. These exercise the public `analyzer::analyze` function
//! end-to-end (parse + run all rules) against small, targeted SQL snippets —
//! one per rule — rather than relying only on the fixture files, so failures
//! point at exactly which rule broke.
//!
//! Run with: cargo test
//!
//! This crate is now structured as lib + bins (see src/lib.rs), so these
//! tests just import the library normally — no path tricks needed.

use sql_analyzer::analyzer;
use sql_analyzer::types::Severity;

fn rule_ids(sql: &str) -> Vec<&'static str> {
    let report = analyzer::analyze("<test>", sql);
    report
        .queries
        .iter()
        .flat_map(|q| q.findings.iter().map(|f| f.rule_id))
        .collect()
}

#[test]
fn detects_select_star() {
    let ids = rule_ids("SELECT * FROM users WHERE id = 1;");
    assert!(ids.contains(&"select-star"), "expected select-star, got {:?}", ids);
}

#[test]
fn does_not_flag_explicit_columns() {
    let ids = rule_ids("SELECT id, name FROM users WHERE id = 1;");
    assert!(!ids.contains(&"select-star"));
}

#[test]
fn detects_missing_where_on_update() {
    let ids = rule_ids("UPDATE users SET status = 'inactive';");
    assert!(ids.contains(&"missing-where-update"));
}

#[test]
fn does_not_flag_update_with_where() {
    let ids = rule_ids("UPDATE users SET status = 'inactive' WHERE id = 1;");
    assert!(!ids.contains(&"missing-where-update"));
}

#[test]
fn detects_missing_where_on_delete() {
    let ids = rule_ids("DELETE FROM sessions;");
    assert!(ids.contains(&"missing-where-delete"));
}

#[test]
fn missing_where_delete_is_critical() {
    let report = analyzer::analyze("<test>", "DELETE FROM sessions;");
    let finding = report
        .queries
        .iter()
        .flat_map(|q| &q.findings)
        .find(|f| f.rule_id == "missing-where-delete")
        .expect("expected a finding");
    assert_eq!(finding.severity, Severity::Critical);
}

#[test]
fn detects_leading_wildcard_like() {
    let ids = rule_ids("SELECT id FROM users WHERE email LIKE '%gmail.com';");
    assert!(ids.contains(&"like-leading-wildcard"));
}

#[test]
fn does_not_flag_trailing_wildcard_like() {
    let ids = rule_ids("SELECT id FROM products WHERE name LIKE 'Acme%';");
    assert!(!ids.contains(&"like-leading-wildcard"));
}

#[test]
fn detects_function_on_column() {
    let ids = rule_ids("SELECT id FROM users WHERE LOWER(email) = 'jane@example.com';");
    assert!(ids.contains(&"function-on-indexed-column"), "got {:?}", ids);
}

#[test]
fn does_not_flag_count_star_comparison() {
    // COUNT(*) = 5 should NOT trigger function-on-indexed-column — there's no
    // bare column being wrapped, `*` isn't a column reference.
    let ids = rule_ids("SELECT 1 FROM orders WHERE id = 1 HAVING COUNT(*) = 5;");
    assert!(!ids.contains(&"function-on-indexed-column"), "got {:?}", ids);
}

#[test]
fn detects_or_chain() {
    let ids = rule_ids(
        "SELECT id FROM products WHERE category_id = 1 OR category_id = 2 OR category_id = 5;",
    );
    assert!(ids.contains(&"or-chain-should-be-in"), "got {:?}", ids);
}

#[test]
fn does_not_flag_two_different_columns_with_or() {
    let ids = rule_ids("SELECT id FROM products WHERE category_id = 1 OR brand_id = 2;");
    assert!(!ids.contains(&"or-chain-should-be-in"), "got {:?}", ids);
}

#[test]
fn detects_missing_limit() {
    let ids = rule_ids("SELECT id, name FROM products;");
    assert!(ids.contains(&"missing-limit"));
}

#[test]
fn does_not_flag_missing_limit_when_where_present() {
    let ids = rule_ids("SELECT id, name FROM products WHERE active = true;");
    assert!(!ids.contains(&"missing-limit"));
}

#[test]
fn detects_cartesian_join() {
    let ids = rule_ids("SELECT a.id, b.id FROM a, b;");
    assert!(ids.contains(&"cartesian-join"), "got {:?}", ids);
}

#[test]
fn does_not_flag_proper_join() {
    let ids = rule_ids("SELECT a.id, b.id FROM a JOIN b ON b.a_id = a.id;");
    assert!(!ids.contains(&"cartesian-join"), "got {:?}", ids);
}

#[test]
fn detects_n_plus_one_pattern() {
    let sql = "
        SELECT * FROM comments WHERE post_id = 1;
        SELECT * FROM comments WHERE post_id = 2;
        SELECT * FROM comments WHERE post_id = 3;
        SELECT * FROM comments WHERE post_id = 4;
    ";
    let ids = rule_ids(sql);
    assert!(ids.contains(&"n-plus-one"), "got {:?}", ids);
}

#[test]
fn does_not_flag_two_similar_queries_as_n_plus_one() {
    // Threshold is 3 — two similar queries shouldn't be enough to flag,
    // since that's common and not necessarily a loop.
    let sql = "
        SELECT * FROM comments WHERE post_id = 1;
        SELECT * FROM comments WHERE post_id = 2;
    ";
    let ids = rule_ids(sql);
    assert!(!ids.contains(&"n-plus-one"), "got {:?}", ids);
}

#[test]
fn clean_query_has_no_findings() {
    let report = analyzer::analyze(
        "<test>",
        "SELECT id, name, email FROM users WHERE id = 42 LIMIT 1;",
    );
    assert_eq!(report.total_findings(), 0, "expected zero findings on a clean query");
}

#[test]
fn malformed_sql_reports_parse_error_not_a_panic() {
    let report = analyzer::analyze("<test>", "SELECT FROM WHERE;;;");
    // The key guarantee under test: this must not panic, and should surface
    // as a parse error on at least one of the split statements.
    assert!(report.queries.iter().any(|q| q.parse_error.is_some()));
}
