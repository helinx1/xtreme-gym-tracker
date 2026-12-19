# Security Hardening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Change the default password, make sessions expire, rate-limit login, send basic security headers, and validate member input at the trust boundary.

**Architecture:** Small additions to `db.rs` (password change, session expiry column) plus one middleware in `main.rs`; no new heavy dependencies. Assumes the Storage (Turso) plan landed first — all db functions below are async `&Conn`.

**Tech Stack:** Rust, axum, sha2 (already present), chrono.

**Spec:** `docs/superpowers/specs/2026-12-19-gym-tracker-v2-design.md` §1

## Global Constraints

- Cookie keeps `HttpOnly; SameSite=Lax` and gains `Secure` (prod only is fine — localhost Chrome treats http as secure context but `Secure` cookies over http://localhost still set; verify logout still clears it).
- Sessions: 7-day lifetime; expired token = logged out; expired rows deleted on next login of any user.
- Rate limit: 5 failures per username per 15 minutes; lockout returns the login page with error (same render as bad password, no special message).
- Headers: `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`, HSTS `max-age=31536000` on responses.
- Input validation: name 1–100 chars required (trim); phone ≤ 30 chars; `plan_months` ∈ {1,3,6,12}; invalid re-renders form with an error, no redirect loop.

## Review Focus

- Old browsers / non-HTTPS dev: HSTS on localhost http is harmless but `Secure` cookie must not break the local smoke test — check login still works locally before prod claim.
- Session token reuse after expiry: an expired token presented to any route = logged out redirect, never 500.
- Rate limiter memory: unbounded map keyed by username grows forever — cap (drop oldest entry or clear when > 10k) or test it can't OOM in a long-running staff day; pin with test.
- Password change while another staff session is logged in as same user: old sessions of that user should be invalidated (delete all sessions for that username) — test pins it.
- Login POST with empty username/password: rate limiter must not count empty username against a shared bucket that locks other staff out.

---

### Task 1: Change password page + db function

**Files:**
- Modify: `src/db.rs` (`change_password`, schema: `users` unchanged; hash re-salt on change)
- Modify: `src/main.rs` (`GET/POST /account/password` routes, auth-gated like other pages)
- Modify: `src/views.rs` (`password_form()`, nav link "Change Password" before Logout)
- Test: `src/db.rs` tests

**Interfaces:**
- Produces: `pub async fn change_password(conn: &Conn, username: &str, current: &str, new: &str) -> Result<bool>` (false = wrong current or unknown user; true = re-hashed with fresh salt, all sessions for that username deleted); route `GET /account/password` renders form, `POST` same path validates.

- [ ] **Step 1: Write failing tests** — wrong current returns false and login still works with old password; correct change returns true and old password fails, new works; other user's sessions untouched except same-username ones deleted.
- [ ] **Step 2: Run** Expected: FAIL.
- [ ] **Step 3: Implement `change_password`** reusing `hash`/`random_hex` from db.rs.
- [ ] **Step 4: Run tests** Expected: PASS.
- [ ] **Step 5: Wire routes + `views::password_form(error: bool)` + nav link; manual login walkthrough.**
- [ ] **Step 6: Commit** `git commit -m "feat: change password"`

### Task 2: Session expiry

**Files:**
- Modify: `src/db.rs` (`AUTH_SCHEMA` gains `expires_at TEXT NOT NULL` via `ALTER TABLE sessions ADD COLUMN expires_at TEXT` migration for existing DBs; new schemas create with column)
- Modify: `src/main.rs` (`create_session` writes expiry = now + 7 days; `session_user` rejects expired; login clears expired rows; cookie gains `Secure`)
- Test: `src/db.rs::admin_login` extended

**Interfaces:**
- Consumes: `create_session(conn, token, username)` — add param or overload: keep signature `create_session(conn, token, username) -> Result<()>` computing expiry internally (7 days) so callers unchanged; `session_user` returns `Option<String>` only for unexpired.
- Produces: cookie string `{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Secure` (keep `Secure` omitted only if local smoke breaks — decide by test).

- [ ] **Step 1: Extend tests** — session older than 7 days (insert `expires_at` in past directly) returns None; fresh returns user; expired rows cleaned after `create_session` call count check optional.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement schema migration + expiry logic + `Secure` flag.**
- [ ] **Step 4: Run tests** PASS; manual: login → wait impossible; craft expired cookie via db directly, expect redirect to /login on `/`.
- [ ] **Step 5: Commit**

### Task 3: Login rate limiter

**Files:**
- Modify: `src/main.rs` (in-memory limiter, checked in `login_post` before verify)
- Test: unit test in `src/main.rs`? — put limiter in its own small module `src/ratelimit.rs` for testability

**Interfaces:**
- Produces: `pub struct Limiter { ... }` with `pub fn check(username: &str) -> bool` (false = locked) and `pub fn record_failure(username: &str)`; window 15 min, threshold 5; entries capped (evict oldest when > 10_000).

- [ ] **Step 1: Write failing tests** — 5 failures lock; 6th login attempt rejected even with correct password; after window passes (inject clock or short window in test via constructor param `Limiter::new(window_secs, threshold, now_fn)`) unlocked; cap eviction test.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement `src/ratelimit.rs`.**
- [ ] **Step 4: Run tests** PASS.
- [ ] **Step 5: Wire into `login_post`** — locked username: skip verify, render login_page(true) with same soon-count logic; empty username not counted.
- [ ] **Step 6: Commit**

### Task 4: Security headers middleware

**Files:**
- Modify: `src/main.rs` (middleware on router)

- [ ] **Step 1: Add `axum::middleware` layer** setting the four headers on every response; `cargo build` clean.
- [ ] **Step 2: Manual verify via curl -I` on local: all four present.**
- [ ] **Step 3: Commit**

### Task 5: Input validation at boundary

**Files:**
- Modify: `src/main.rs` (`create`, `edit_post` handlers)
- Modify: `src/views.rs` (`add_form(error: Option<&str>)`, `edit_form` error slot) — signature change
- Test: handler-level tests hard without HTTP client; validate via unit-testable pure fn `validate_member(name, phone, plan_months) -> Result<(), &'static str>` in `src/models.rs` or main; test it.

**Interfaces:**
- Produces: `pub fn validate_member(name: &str, phone: &str, plan_months: u32) -> Result<(), &'static str>`; handlers re-render form with error instead of redirect on invalid; valid path unchanged.

- [ ] **Step 1: Write failing tests** — name empty/101 chars invalid; phone 31 chars invalid; plan 2 months invalid; plan 12 valid; name 100 valid.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement validate + wire `create` (re-render `/new` with error) and `edit_post` (re-render edit form with error, keep member found).**
- [ ] **Step 4: Run tests** PASS; manual invalid-plan POST shows error not silent redirect.
- [ ] **Step 5: Commit** `git commit -m "feat: security hardening"`
