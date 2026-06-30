//! Ties parsing + rules together: takes raw SQL text (possibly multiple
//! statements separated by semicolons), parses each one, runs every rule
//! against it, and produces a structured report.

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

use crate::rules;
use crate::types::{AnalysisReport, QueryReport};

/// Analyze a block of SQL text (one or more statements) and produce a full
/// report. Uses the PostgreSQL dialect by default, since that's InfraEngine's
/// primary target — see README for notes on supporting other dialects.
pub fn analyze(source_name: &str, sql_text: &str) -> AnalysisReport {
    let dialect = PostgreSqlDialect {};

    // sqlparser can fail on the whole batch if any single statement is
    // malformed. To keep one bad query from hiding feedback on the others,
    // we split on `;` ourselves and parse each statement independently.
    // This is a simple split (doesn't account for semicolons inside string
    // literals) — see README "Known limitations".
    let statement_texts: Vec<&str> = sql_text
        .split(';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut queries = Vec::new();
    let mut parsed_statements = Vec::new();
    let mut parsed_indices = Vec::new();

    for (idx, stmt_text) in statement_texts.iter().enumerate() {
        match Parser::parse_sql(&dialect, stmt_text) {
            Ok(mut stmts) if !stmts.is_empty() => {
                // A single statement_text should parse to exactly one
                // Statement; if sqlparser somehow returns more, just take
                // the first and proceed rather than panicking.
                let stmt = stmts.remove(0);
                let findings = rules::run_all(&stmt);

                parsed_statements.push(stmt);
                parsed_indices.push(idx);

                queries.push(QueryReport {
                    query_index: idx,
                    raw_sql: stmt_text.to_string(),
                    findings,
                    parse_error: None,
                });
            }
            Ok(_) => {
                // Parsed to zero statements (e.g. an empty/comment-only chunk) — skip silently.
            }
            Err(e) => {
                queries.push(QueryReport {
                    query_index: idx,
                    raw_sql: stmt_text.to_string(),
                    findings: Vec::new(),
                    parse_error: Some(e.to_string()),
                });
            }
        }
    }

    // Batch-level N+1 detection across all successfully-parsed statements.
    let n_plus_one_hits = rules::n_plus_one::check_batch(&parsed_statements);
    for (local_idx, finding) in n_plus_one_hits {
        let original_query_index = parsed_indices[local_idx];
        if let Some(report) = queries
            .iter_mut()
            .find(|q| q.query_index == original_query_index)
        {
            report.findings.push(finding);
        }
    }

    AnalysisReport {
        source_name: source_name.to_string(),
        queries,
    }
}
