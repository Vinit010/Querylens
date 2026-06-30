//! QueryLens web server — serves the analysis API and the static frontend.
//!
//! Routes:
//!   POST /api/analyze        — body: { "sql": "..." }  -> AnalysisReport JSON
//!   POST /api/analyze/file   — multipart file upload (.sql file) -> AnalysisReport JSON
//!   GET  /api/health         — basic health check
//!   GET  /*                  — serves static frontend files from ./public
//!
//! Run with: cargo run --bin querylens-server
//! Listens on 0.0.0.0:3000 by default (override with PORT env var).

use std::net::SocketAddr;

use axum::extract::{DefaultBodyLimit, Multipart};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use sql_analyzer::analyzer;

/// Requests larger than this are rejected outright (defends against someone
/// pasting/uploading a multi-hundred-MB file at an unmetered free endpoint).
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024; // 2 MB — generous for SQL text

#[derive(Debug, Deserialize)]
struct AnalyzeRequest {
    sql: String,
    /// Optional label shown in the report (e.g. original filename if the
    /// frontend wants to send pasted text but still name it).
    #[serde(default)]
    source_name: Option<String>,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber_init();

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/analyze", post(analyze_text))
        .route("/api/analyze/file", post(analyze_file))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        // Serve the static frontend (public/index.html etc.) for any path
        // not matched by the API routes above.
        .fallback_service(ServeDir::new("public"));

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    println!("QueryLens server listening on http://{}", addr);
    println!("  POST /api/analyze        (JSON body: {{\"sql\": \"...\"}})");
    println!("  POST /api/analyze/file   (multipart file upload, field name \"file\")");
    println!("  Static frontend served from ./public");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind to address — is the port already in use?");

    axum::serve(listener, app)
        .await
        .expect("server error");
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok", "service": "querylens-api" }))
}

async fn analyze_text(Json(payload): Json<AnalyzeRequest>) -> impl IntoResponse {
    if payload.sql.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "No SQL provided. The \"sql\" field was empty.".to_string(),
            }),
        )
            .into_response();
    }

    let source_name = payload.source_name.unwrap_or_else(|| "pasted-query".to_string());
    let report = analyzer::analyze(&source_name, &payload.sql);

    Json(report).into_response()
}

async fn analyze_file(mut multipart: Multipart) -> impl IntoResponse {
    // Pull the first field that looks like a file upload. We don't assume
    // a specific field name beyond "file" being the documented convention,
    // but fall back to accepting whatever's there so slightly different
    // frontend form field naming doesn't silently break this endpoint.
    let mut sql_text: Option<String> = None;
    let mut file_name: Option<String> = None;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse {
                        error: format!("Malformed upload: {}", e),
                    }),
                )
                    .into_response();
            }
        };

        file_name = field.file_name().map(|s| s.to_string()).or(file_name);

        match field.text().await {
            Ok(text) => {
                sql_text = Some(text);
            }
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse {
                        error: format!(
                            "Could not read uploaded file as UTF-8 text: {}. Make sure it's a plain .sql text file.",
                            e
                        ),
                    }),
                )
                    .into_response();
            }
        }
    }

    let Some(sql_text) = sql_text else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "No file content received. Make sure the upload includes a file field.".to_string(),
            }),
        )
            .into_response();
    };

    if sql_text.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Uploaded file is empty.".to_string(),
            }),
        )
            .into_response();
    }

    let source_name = file_name.unwrap_or_else(|| "uploaded-file.sql".to_string());
    let report = analyzer::analyze(&source_name, &sql_text);

    Json(report).into_response()
}

/// Minimal stand-in so we don't need to pull in the full `tracing-subscriber`
/// crate just for a "did the server start" log line. TraceLayer above still
/// emits `tracing` events; without a subscriber installed they're simply
/// dropped rather than printed, which is an acceptable default for a first
/// version (add `tracing-subscriber` as a dependency later if you want
/// structured request logs).
fn tracing_subscriber_init() {}
