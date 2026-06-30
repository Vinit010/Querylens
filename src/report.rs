//! Renders an AnalysisReport to the terminal with color-coded severity.

use colored::Colorize;

use crate::types::{AnalysisReport, Severity};

pub fn print_report(report: &AnalysisReport) {
    println!("\n{}", format!("InfraEngine SQL Analyzer — {}", report.source_name).bold());
    println!("{}", "─".repeat(60));

    if report.queries.is_empty() {
        println!("{}", "No SQL statements found to analyze.".yellow());
        return;
    }

    for query in &report.queries {
        let header = format!("Query #{}", query.query_index + 1);
        println!("\n{}", header.bold().underline());
        println!("{}", truncate_for_display(&query.raw_sql));

        if let Some(err) = &query.parse_error {
            println!("  {} Could not parse this statement: {}", "[PARSE ERROR]".red().bold(), err);
            continue;
        }

        if query.is_clean() {
            println!("  {} No issues found.", "[OK]".green().bold());
            continue;
        }

        for finding in &query.findings {
            let tag = severity_tag(finding.severity);
            println!("  {} [{}] {}", tag, finding.rule_id, finding.message);
            println!("      {} {}", "→".dimmed(), finding.suggestion.dimmed());
        }
    }

    println!("\n{}", "─".repeat(60));
    print_summary(report);
}

fn severity_tag(severity: Severity) -> colored::ColoredString {
    match severity {
        Severity::Info => "[INFO]".blue().bold(),
        Severity::Warning => "[WARN]".yellow().bold(),
        Severity::Critical => "[CRITICAL]".red().bold(),
    }
}

fn print_summary(report: &AnalysisReport) {
    let total = report.total_findings();
    let critical_count: usize = report
        .queries
        .iter()
        .flat_map(|q| &q.findings)
        .filter(|f| f.severity == Severity::Critical)
        .count();
    let warning_count: usize = report
        .queries
        .iter()
        .flat_map(|q| &q.findings)
        .filter(|f| f.severity == Severity::Warning)
        .count();
    let info_count: usize = report
        .queries
        .iter()
        .flat_map(|q| &q.findings)
        .filter(|f| f.severity == Severity::Info)
        .count();
    let parse_errors = report.queries.iter().filter(|q| q.parse_error.is_some()).count();

    println!(
        "Summary: {} queries analyzed, {} findings ({} critical, {} warning, {} info), {} parse errors.",
        report.queries.len(),
        total,
        critical_count,
        warning_count,
        info_count,
        parse_errors
    );

    if critical_count > 0 {
        println!("{}", "⚠ Critical issues found — review before running these queries in production.".red().bold());
    }
}

/// Keep terminal output readable for long queries by truncating display
/// (the full query is always still available in any JSON/file export).
fn truncate_for_display(sql: &str) -> String {
    const MAX_LEN: usize = 200;
    let collapsed: String = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.len() > MAX_LEN {
        format!("{}...", &collapsed[..MAX_LEN])
    } else {
        collapsed
    }
}
