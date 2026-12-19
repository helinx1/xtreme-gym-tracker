# Xtreme Gym Tracker V2 — design (2026-12-19)

Status: draft for approval. Scope chosen by the user: security hardening, staff accounts +
digest, persistent storage, design polish round 2.

## Intent

The V1 tracker works (members, expiry, expiring-soon, renew/edit/delete/search, admin login,
deployed on Vercel). V2 makes it safe to run a real gym on: data that survives, accounts beyond
one shared password, and a UI that feels finished.

## Goals

- Member data persists across Vercel cold starts.
- More than one person can use the app safely; the default password is changeable.
- Sessions expire; the login form resists brute force; basic security headers are sent.
- Staff get a weekly expiring-soon digest without manual checking.
- UI polish: favicon, stat-card filters, page headings, renew confirmation.

## Non-goals

Payments, member photos, QR check-in, mobile apps, reports/CSV, email login. (Same list as V1.)

## Constraints

- Rust + axum + maud + SQLite-style storage; server-rendered (no JS framework).
- Deploy stays on Vercel (Docker image, `$PORT`).
- Small gym scale: a handful of staff, hundreds of members. Simplicity beats throughput.

## 1. Security hardening

- **Change password**: `GET/POST /account/password` (current + new password). Verifies current,
  re-hashes with a fresh salt, updates the user row. Linked from the nav.
- **Session expiry**: `sessions` gains `expires_at`; `session_user` rejects expired tokens
  (7-day lifetime); expired rows are cleaned on each login.
- **Cookie flags**: add `Secure` (site is HTTPS on Vercel; Chrome treats localhost as secure).
  Keep `HttpOnly; SameSite=Lax`. CSRF: `SameSite=Lax` already blocks cross-site POSTs; a token is
  deferred (noted, not built).
- **Login rate limit**: in-memory map username → (failures, window start); 5 failures per
  15 minutes locks that username's login for 15 minutes. Single-process app, so no shared store.
- **Security headers**: one small middleware sets `X-Content-Type-Options: nosniff`,
  `X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`, and HSTS.
- **Input validation** at the trust boundary: name 1–100 chars (required), phone ≤ 30 chars,
  `plan_months` must be one of 1/3/6/12 (re-render the form with an error otherwise).

## 2. Staff accounts + weekly digest

- **Roles**: `users` gains `role` (`admin` | `staff`); seeded admin is `admin`. Both roles may
  do everything member-related; only admins see `/account/staff` to create more staff accounts
  (username + password, admin-chosen).
- **Digest**: Vercel cron (weekly, Monday 08:00 PHT) calls `GET /cron/digest`; the endpoint
  emails the Expiring-Soon list via the Resend HTTP API (`ureq`, one POST; env
  `RESEND_API_KEY`, `DIGEST_EMAIL`). If the env is unset it logs instead of sending. The endpoint
  checks `Authorization: Bearer $CRON_SECRET` (Vercel cron header) before running.

## 3. Persistent storage

- **Decision: Turso (libSQL)** — SQLite-flavoured SQL (TEXT dates keep working), free tier,
  one env var pair (`TURSO_URL`, `TURSO_TOKEN`); local file mode keeps unit tests possible.
- `db.rs` becomes async (`turso` crate): functions take `&turso::Connection`, handlers `await`.
  The `Mutex<rusqlite::Connection>` state is replaced by a shared async connection.
- Approaches considered:
  - *Vercel Postgres*: native to Vercel but forces a SQL/type rewrite (SERIAL/DATE, `$1` params).
  - *Keep `/tmp` SQLite + backups*: cheapest, but cold starts still lose data — rejected.
  - *Turso*: chosen — least query churn, keeps SQLite semantics.
- Fallback: if the `turso` crate misbehaves, `rusqlite` against a local file plus a daily export
  is the escape hatch (noted, not built).

## 4. Design polish round 2

- **Favicon**: the XGM badge SVG as a `data:` URI `<link rel="icon">`; same SVG in a tiny
  `manifest.json` (served at `/manifest.json`) for Add-to-Home-Screen.
- **Stat cards as filters**: each card links to `/?status=valid|expiring|expired` (or all);
  `index` filters accordingly. Cards stay the same look, get `cursor:pointer` on hover.
- **Page headings**: each view renders an `h2` ("Members", "Expiring Soon", "Add Member",
  "Edit Member") above its content.
- **Renew confirmation**: `onclick="return confirm(...)"` on the Renew button (one attribute,
  no JS framework).

## Parts of the how that are decisions (not user agreements)

- Resend over SMTP/SDK: one HTTP POST, no heavy dependency (`ureq`).
- In-memory rate limiter over a DB table: single process, simpler.
- `confirm()` over a modal: least code for the protection asked.

## What's left for the builder

Exact `turso` crate API shape, cron schedule string in `vercel.json`, and whether the manifest
needs PNG icons for older phones (SVG accepted by modern Chrome; ship SVG, note PNG as optional).

## Verification plan

- Unit tests: validation rules, rate limiter, session expiry, role gating (tokio tests on a local
  Turso file).
- Manual: change password end-to-end, login lockout, digest with a fake Resend (log mode),
  stat-card filters, favicon renders, mobile 390px still stacks.
- Redeploy to Vercel; set env vars; confirm two-device access.