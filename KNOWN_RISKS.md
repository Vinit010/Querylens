# Known risks — read this before debugging build errors

I (Claude) wrote this entire project without a Rust toolchain available — no
`cargo`, no internet access to check docs.rs for the exact `sqlparser` 0.52
API. I wrote it carefully from what I know of the crate, but **this code has
never been compiled**. If `cargo build` fails, start here — these are the
specific spots most likely to need a small fix to match the real API.

## Most likely trouble spots

1. **`src/rules/function_on_column.rs` — `FunctionArguments`, `FunctionArg`, `FunctionArgExpr`**

   I assumed `Function.args` is a `FunctionArguments` enum with a `List`
   variant containing `args: Vec<FunctionArg>`, and that a bare column
   argument parses as `FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Identifier(_)))`.

   This shape is correct for fairly recent `sqlparser` versions, but this
   exact part of the AST has changed across versions more than most. If this
   doesn't compile, the fix is almost always: open whatever error rustc gives
   you, look at the actual `Function` struct definition it points to (or run
   `cargo doc --open -p sqlparser` and search for `struct Function`), and
   adjust the match arm in `wraps_a_bare_column()` to match. The *logic*
   (find a function call with exactly one bare-column argument) is right —
   only the exact pattern-matching syntax might need adjusting.

2. **`src/rules/n_plus_one.rs` — `Value::Placeholder`**

   I used `Value::Placeholder(String)` as a stand-in value to "blank out"
   literals when comparing query shapes. If this variant doesn't exist or
   has a different shape in 0.52, swap it for any other `Value` variant —
   the only requirement is that it's a value sqlparser can render back to a
   string via `.to_string()`, and that it's distinct from real literals.
   `Value::Null` would also work fine as a placeholder if `Placeholder` is wrong.

3. **`src/rules/expr_walk.rs` and `missing_where.rs` — `Statement::Delete(delete)`**

   I assumed `Statement::Delete` is a single-field tuple variant wrapping a
   `Delete` struct with a `.selection` field. Some versions instead make
   `Delete` a struct-variant directly on `Statement` (i.e.
   `Statement::Delete { selection, .. }` instead of `Statement::Delete(Delete { selection, .. })`).
   If you get a pattern-match error here, try the struct-variant form instead.

4. **General**: every other AST type used (`SelectItem`, `SetExpr`, `Expr::Like`,
   `Expr::Between`, `Expr::InList`, `BinaryOperator`, etc.) is from the stable,
   long-unchanged core of `sqlparser` and is very unlikely to need changes.
   The risk is concentrated in the three spots above.

## How to fix things efficiently if it doesn't compile

```bash
cargo build 2>&1 | head -50
```

Rust's compiler errors for "no variant named X" or "no field Y" are usually
extremely explicit about what the *actual* shape is — they'll often suggest
the fix directly. This is a case where letting the compiler guide the fix is
faster than reading docs.

If you'd rather not debug Rust type errors, paste the first compiler error
back to Claude — these four spots are narrow enough that a fix should be a
five-minute, low-risk patch, not a rewrite.

## What I'm confident about

- The **rule logic itself** (what each check is looking for, and why) is sound
  and doesn't depend on getting an exact AST shape right — worst case, a rule
  under- or over-fires until the pattern match is corrected.
- The **CLI plumbing** (`clap`, file/stdin reading, JSON output) doesn't
  touch `sqlparser` at all and should compile as-is.
- The **test fixtures** in `tests/fixtures/` are plain SQL files with no Rust
  code, so they're risk-free.

---

## New section: the web server (src/bin/server.rs), added when converting to QueryLens SaaS

Same situation as before — no toolchain, no internet, written carefully from
memory of the `axum` 0.7 / `tower-http` 0.6 API surface. The analysis engine
itself (everything above this section) was already proven to compile and
pass all 20 tests in your own run — that risk is retired. The server is new
and unverified. Most likely trouble spots, roughly in order of how likely
they are to need a fix:

1. **`DefaultBodyLimit::max(...)` placement** — I applied this as a layer on
   the whole `Router`. In some axum versions/configurations, body limits
   need to be applied per-route or interact differently with `Multipart`
   extraction (multipart has its own internal limits too). If uploads above
   a certain size behave unexpectedly (silently truncate, or reject smaller
   files than expected), this is the first place to check.

2. **`Multipart` field iteration (`field.text()` / `field.file_name()`)** —
   I assumed `axum::extract::Multipart` has an async `next_field()` returning
   an `Option<Field>`, and `Field` has `.file_name()` (sync, `Option<&str>`)
   and `.text()` (async, consumes the field, returns `Result<String, _>`).
   This is correct for the 0.7-era API as I know it, but field-consumption
   order matters in some versions (e.g. you may need to read `.file_name()`
   before calling `.text()`, not after) — if the upload tab doesn't work,
   check the order of those two calls in `analyze_file()`.

3. **`tower_http::services::ServeDir` + `.fallback_service(...)`** — I
   assumed `Router::fallback_service()` takes anything implementing `Service`
   (which `ServeDir` does) and that this is the correct way to serve static
   files alongside API routes on the same `Router`. If static files don't
   load, double check this pattern against axum 0.7's actual
   `fallback`/`fallback_service` signature — it's changed shape across
   major axum versions before.

4. **CORS via `tower_http::cors::CorsLayer`** — straightforward, low risk,
   but `Any` for both origin and headers is intentionally permissive (this
   is a public, unauthenticated free tool — there's no session/cookie to
   protect). Tighten this once you have a real domain and want to restrict
   which sites can call the API directly.

5. **`#[tokio::main]` + `tokio::net::TcpListener` + `axum::serve(...)`** —
   this is the standard axum 0.7 startup pattern as I know it (replacing the
   older `axum::Server::bind()` from 0.6). Lower risk than the items above,
   but flagging it since axum's startup API did change between major
   versions and I can't confirm 0.7 specifically without compiling.

### How to debug server.rs specifically

```bash
cargo build --bin querylens-server 2>&1 | head -60
```

Same advice as before: Rust's compiler errors here are typically explicit
("no method named X on type Y", "expected Z, found W") and point directly at
the fix. If the paste-mode tab works but upload doesn't (or vice versa),
that narrows it to items 1-2 above immediately.
