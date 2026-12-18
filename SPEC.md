# Spec: Xtreme Gym Membership Tracker — V1

## Objective

A small web app used by several staff at Xtreme Gym Marikina to track member
memberships, validity, and contact details. Built in Rust.

User stories:

1. As staff, I can add a member with **name**, **contact number**,
   **Facebook account link**, **start date** (default: today), and **plan
   length** (preset months). The app computes the expiry date from
   start date + plan.
2. I can see every member's **days remaining** and a status chip:
   **Valid**, **Expiring soon** (expiry within the next 7 days), or
   **Expired**.
3. A dedicated **Expiring Soon** section lists members whose membership
   ends within 7 days, soonest first.
4. I can **renew** a member (extend the expiry by one plan-length period),
   **edit** contact details, or **delete** a member.
5. I can **search** members by name or contact number.

## Tech Stack

- Rust (stable), `axum` web server, `tokio`
- Deployed on **Vercel** as a Rust serverless function via the
  `vercel_runtime` crate (axum adapter) — free tier, git-push deploys
- **Turso (libSQL/SQLite)** for the database via the `turso` crate —
  SQLite-compatible so the SQL stays simple; free tier. Local dev uses a
  local SQLite file with the same client; production uses a Turso URL
- Deployed as a **Docker container** (Vercel's documented Rust path):
  multi-stage build, binds `0.0.0.0:$PORT`. Note: a single container
  instance shares one SQLite file; if staff grow or instances multiply,
  move to Turso/Postgres (deferred).
- `maud` for type-safe HTML templates (no separate template engine)
- `chrono` for date math
- Secrets (`TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`) live in Vercel env
  vars, never in the repo

## Commands

- Dev: `vercel dev` (serves at http://localhost:3000, emulates the
  Vercel runtime) or `cargo run` for pure-logic checks
- Build: `cargo build --release`
- Test: `cargo test`
- Deploy: `vc --prod` (or push to the connected Git repo)

## Project Structure

```
xtreme-gym-tracker/
  api/
    axum.rs      → Vercel serverless entry point (vercel_runtime)
  src/
    lib.rs       → crate root, exports modules
    db.rs        → Turso/local-SQLite connection + queries
    models.rs    → Member struct + pure status/date logic (unit tested)
    views.rs     → maud page templates (member list, add form, expiring-soon)
  tests/
    web.rs       → route smoke tests via axum oneshot client
  vercel.json    → Vercel config if needed
  members.db     → local dev data (gitignored)
```

## Code Style

Pure, testable domain logic in `models.rs`; everything HTTP-related stays
thin in `main.rs`:

```rust
pub enum Status { Valid, ExpiringSoon, Expired }

/// Classify a membership by days remaining (expiry - today).
pub fn status_for(days_remaining: i64) -> Status {
    match days_remaining {
        n if n < 0 => Status::Expired,
        n if n <= 7 => Status::ExpiringSoon,
        _ => Status::Valid,
    }
}
```

Conventions: snake_case functions, `Result` over panics at I/O
boundaries, validated inputs at the form handler.

## Testing Strategy

- `cargo test` runs: unit tests for expiry computation
  (`checked_add_months`), status classification (all three branches,
  boundary at exactly 7 days and 0 days), and DB round-trips using an
  in-memory SQLite.
- Route smoke tests: add-member POST → appears in list; expiring-soon
  page only includes members within 7 days.
- No coverage target beyond all branches of `status_for` and date math.

## Boundaries

- Always: validate inputs (non-empty name, plausible phone, valid
  facebook URL), run `cargo test` before commits, keep HTML escaping via maud.
- Ask first: SQLite schema changes, new dependencies, changing the port.
- Never: commit `members.db`, store secrets, add auth-less public internet
  exposure without flagging it.

## Success Criteria

- Adding a member with a plan persists it; list shows computed expiry,
  days remaining, and correct status chip.
- A member expiring in ≤7 days appears in the **Expiring Soon** section,
  sorted soonest first; one expiring in 8 days does not.
- Renewing extends expiry by the plan length and the status updates.
- The app is deployed on Vercel; two staff on different devices can
  view/edit the same member list from the deployment URL.
- `cargo test` passes; `vc --prod` deploys cleanly.

## Out of Scope (Deferred)

- Login/accounts — trusted LAN staff for V1; revisit if shared or remote.
- Auto reminders (SMS/Facebook messages) — contact fields exist, sending
  is a later version.
- Payment/receipt tracking.
- Reports & stats (member count, churn, revenue).
- CSV import/export.
- Member photos.

## Open Questions

1. ~~Plan presets~~ — settled: **1, 3, 6, 12 months**.
2. ~~Deployment~~ — settled: **Vercel** (not LAN).
3. Branding: the real business is **Xtreme GYM Marikina Heights** (FB:
   `xtremegymmarikinaheights`), but Facebook blocks scraping the logo
   image. Either the owner provides the logo file/screenshot, or we
   design one in a bold gym style. Decision needed before UI polish.
