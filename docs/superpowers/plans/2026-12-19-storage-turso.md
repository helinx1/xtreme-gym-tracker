# Storage (Turso) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Member and user data survives Vercel cold starts by moving from `/tmp` SQLite to Turso (libSQL), keeping SQL and date handling as close to rusqlite as possible.

**Architecture:** `db.rs` becomes async over a shared Turso connection; handlers await instead of locking a `Mutex<rusqlite::Connection>`. SQL is unchanged except where async requires it; `MEMBERS_DB` env is replaced by `TURSO_URL` + `TURSO_TOKEN` (local dev falls back to a file URL so unit tests run offline).

**Tech Stack:** Rust, axum, turso/libsql crate (builder picks exact crate per spec §3 "What's left for the builder"), chrono unchanged.

**Spec:** `docs/superpowers/specs/2026-12-19-gym-tracker-v2-design.md` §3

## Global Constraints

- All member SQL stays SQLite-flavoured; TEXT dates (`YYYY-MM-DD`) unchanged; `date(...)` SQL function in `renew` must keep working or be replaced by an equivalent that preserves behavior.
- Env vars: `TURSO_URL`, `TURSO_TOKEN` required in prod; missing token = fail startup with a clear panic message (do not silently fall back to `/tmp`).
- Local tests run against a file-backed Turso/libSQL instance or in-memory; no network needed.
- Dockerfile: no `MEMBERS_DB` mount assumptions; env passed at runtime by Vercel.

## Review Focus

- Connection outage mid-request (Turso hiccup): handlers must not panic — return 500 page, never a hung request.
- Startup with existing Turso DB missing tables: schema must self-create (`CREATE TABLE IF NOT EXISTS`), same as today.
- `renew` uses SQLite `date(...)` — if the Turso/libSQL dialect drops it, behavior must be verified identical (expiry + plan_months months, calendar-aware).
- Unicode names/phones round-trip through Turso exactly (UTF-8, no mojibake).
- Two concurrent requests: async connection pool must not interleave a single connection's transactions (no Mutex needed if connection is pooled/cloneable; pin it with a test).

---

### Task 1: Dependency swap + async `open`

**Files:**
- Modify: `Cargo.toml` (remove rusqlite only after Task 5 passes; add turso/libsql crate + any needed feature)
- Modify: `src/db.rs` (`open`)
- Test: `src/db.rs` tests (extend `open` test)

**Interfaces:**
- Consumes: existing `SCHEMA`, `AUTH_SCHEMA`, `seed_admin` call sites in `main.rs`
- Produces: `pub async fn open(path_or_url: &str, token: Option<&str>) -> Result<Conn, Error>` returning a connection type `Conn` that is `Clone + Send`; `SCHEMA`/`AUTH_SCHEMA` executed on open.

- [ ] **Step 1: Write the failing test** — `open(":memory:")` style local URL succeeds and `members` table exists via a raw query.
- [ ] **Step 2: Run test to verify it fails** — `cargo test db::open_test` Expected: FAIL (compile error, crate missing).
- [ ] **Step 3: Add crate to `Cargo.toml`** and implement `open` executing both schemas.
- [ ] **Step 4: Run test** Expected: PASS.
- [ ] **Step 5: Commit** `git add Cargo.toml src/db.rs && git commit -m "feat: async turso storage open"`

### Task 2: Async member queries (`add`, `list`, `get`, `update_contact`, `renew`, `delete`)

**Files:**
- Modify: `src/db.rs` (all member functions, signatures only — SQL unchanged)
- Test: `src/db.rs` existing tests rewritten async

**Interfaces:**
- Produces: every member function becomes `pub async fn f(conn: &Conn, ...) -> Result<...>` with identical parameters/returns as today (`add -> rusqlite::Result<i64>` becomes `Result<i64>` of the new crate's error type; `list -> Vec<Member>`; `get -> Option<Member>`; renew/delete/update_contact -> `Result<()>`).

- [ ] **Step 1: Rewrite the two existing db tests (`add_and_list`, `renew_extends`) as async** against the new signatures; run → FAIL (old signatures gone).
- [ ] **Step 2: Implement the six functions** keeping SQL verbatim except `renew`'s `date(...)` if unsupported.
- [ ] **Step 3: Run tests** Expected: PASS (5 db tests).
- [ ] **Step 4: Commit**

### Task 3: Auth functions async (`seed_admin`, `verify_login`, `create_session`, `session_user`)

**Files:**
- Modify: `src/db.rs` auth section
- Test: `src/db.rs::admin_login` async rewrite

**Interfaces:**
- Consumes: Task 2's `Conn`/error types
- Produces: `pub async fn seed_admin(conn: &Conn) -> Result<()>`; `verify_login -> bool`; `create_session -> Result<()>`; `session_user -> Option<String>` — same params as today.

- [ ] **Step 1: Rewrite `admin_login` test async; run → FAIL**
- [ ] **Step 2: Implement the four functions** (SQL unchanged).
- [ ] **Step 3: Run tests** Expected: PASS.
- [ ] **Step 4: Commit**

### Task 4: `main.rs` async handlers + state

**Files:**
- Modify: `src/main.rs` (every handler, `current_user`, `expiring_soon`, `router`, `main`)
- Test: end-to-end smoke via `cargo run` + curl (manual, in verification)

**Interfaces:**
- Consumes: Task 2/3 signatures; `type Db = Arc<Conn>` replaces `Arc<Mutex<rusqlite::Connection>>`
- Produces: handlers `async fn` awaiting db calls; `db.lock().unwrap()` deleted everywhere; logout's inline `conn.execute(...)` becomes `db::delete_session(&conn, token)` — add that function in Task 3's file (signature `pub async fn delete_session(conn: &Conn, token: &str) -> Result<()>`, DELETE SQL).

- [ ] **Step 1: Change `type Db` and `main()` to open Turso with `TURSO_URL`/`TURSO_TOKEN` (local fallback file URL when unset), pass `Arc<Conn>`.**
- [ ] **Step 2: Convert `current_user`, `expiring_soon`, and all handlers** to await; keep response shapes identical (same routes, same redirects).
- [ ] **Step 3: `cargo build`** Expected: no errors.
- [ ] **Step 4: Commit**

### Task 5: rusqlite removal + offline verification

**Files:**
- Modify: `Cargo.toml` (drop rusqlite if unused), `src/db.rs` tests
- Test: full `cargo test`

- [ ] **Step 1: Remove `rusqlite` dependency; `cargo test`** Expected: all green offline against local file URL.
- [ ] **Step 2: `cargo build --release` clean.**
- [ ] **Step 3: Commit** `git commit -m "feat: turso storage"`

### Task 6: Deploy env + migration note

**Files:**
- Modify: Dockerfile unchanged; Vercel env `TURSO_URL`/`TURSO_TOKEN` set via `vercel.cmd env add`

- [ ] **Step 1: Set prod env vars, redeploy, verify login + add member on production** (manual).
- [ ] **Step 2: Commit nothing code-wise; note data: existing `/tmp` members do not migrate — Turso starts empty; re-add members or import before staff use.**
