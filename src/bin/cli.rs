use std::fs;
use std::io::{self, Read};
use std::process::ExitCode;

use clap::Parser as ClapParser;

use sql_analyzer::{analyzer, report, types};

/// InfraEngine SQL Analyzer — finds common performance and correctness
/// anti-patterns in SQL queries without needing a database connection.
#[derive(ClapParser, Debug)]
#[command(name = "sql-analyzer", version, about)]
struct Cli {
    /// Path to a .sql file to analyze. If omitted, reads SQL from stdin.
    file: Option<String>,

    /// Exit with a non-zero status if any Critical findings are present.
    /// Useful for CI pipelines that should fail the build on dangerous SQL.
    #[arg(long)]
    fail_on_critical: bool,

    /// Output findings as JSON instead of the human-readable report.
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let (source_name, sql_text) = match &cli.file {
        Some(path) => match fs::read_to_string(path) {
            Ok(contents) => (path.clone(), contents),
            Err(e) => {
                eprintln!("Could not read file '{}': {}", path, e);
                return ExitCode::FAILURE;
            }
        },
        None => {
            let mut buffer = String::new();
            if let Err(e) = io::stdin().read_to_string(&mut buffer) {
                eprintln!("Could not read SQL from stdin: {}", e);
                return ExitCode::FAILURE;
            }
            ("<stdin>".to_string(), buffer)
        }
    };

    if sql_text.trim().is_empty() {
        eprintln!("No SQL provided. Pass a file path or pipe SQL into stdin.");
        return ExitCode::FAILURE;
    }

    let result = analyzer::analyze(&source_name, &sql_text);

    if cli.json {
        match print_json(&result) {
            Ok(_) => {}
            Err(e) => {
                eprintln!("Failed to serialize report as JSON: {}", e);
                return ExitCode::FAILURE;
            }
        }
    } else {
        report::print_report(&result);
    }

    if cli.fail_on_critical && result.has_critical() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Minimal hand-rolled JSON output (no serde dependency, to keep the crate
/// list small) — good enough for piping into other tools or CI artifacts.
fn print_json(report: &types::AnalysisReport) -> Result<(), std::fmt::Error> {
    use std::fmt::Write;
    let mut out = String::new();

    write!(out, "{{\"source\":\"{}\",\"queries\":[", json_escape(&report.source_name))?;

    for (i, q) in report.queries.iter().enumerate() {
        if i > 0 {
            write!(out, ",")?;
        }
        write!(
            out,
            "{{\"index\":{},\"sql\":\"{}\",\"parse_error\":{},\"findings\":[",
            q.query_index,
            json_escape(&q.raw_sql),
            match &q.parse_error {
                Some(e) => format!("\"{}\"", json_escape(e)),
                None => "null".to_string(),
            }
        )?;

        for (j, f) in q.findings.iter().enumerate() {
            if j > 0 {
                write!(out, ",")?;
            }
            write!(
                out,
                "{{\"rule\":\"{}\",\"severity\":\"{}\",\"message\":\"{}\",\"suggestion\":\"{}\"}}",
                f.rule_id,
                f.severity,
                json_escape(&f.message),
                json_escape(&f.suggestion)
            )?;
        }

        write!(out, "]}}")?;
    }

    write!(out, "]}}")?;
    println!("{}", out);
    Ok(())
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}
