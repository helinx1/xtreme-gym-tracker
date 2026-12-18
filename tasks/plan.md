# Implementation Plan: Xtreme Gym Membership Tracker

Source spec: `SPEC.md` (approved, V1)

## Overview

A Rust web app on Vercel that lets Xtreme Gym Marikina Heights staff track
members, their membership validity (computed from plan length), and contact
details (phone + Facebook link), with a dedicated "Expiring Soon" section
for memberships ending within 7 days.

## Architecture Decisions

- **Vercel Rust serverless function** (`vercel_runtime` crate, axum
  adapter) over Docker: free tier, no image builds, git-push deploys.
- **Turso/libSQL** over Vercel Postgres: SQLite dialect keeps the SQL and
  date handling simple; same client works for local dev (file) and prod
  (URL), so no dual-DB code path.
- **maud** over Askama: type-safe HTML inline, no template files to keep
  in sync on a small app.
- Pure domain logic (`models.rs`) isolated from HTTP so the expiry/status
  rules are unit-testable without a server.

## Task List

### Phase 1: Foundation
- [ ] Task 1: Scaffold — Cargo project, `api/axum.rs` Vercel entry, hello
      route, `vercel dev` runs locally.
- [ ] Task 2: DB layer — Turso/local-SQLite connection, members schema,
      add + list queries, in-memory SQLite tests.

### Checkpoint: Foundation
- [ ] `cargo test` passes; hello route renders locally.

### Phase 2: Core Features
- [ ] Task 3: Add-member flow — form (name, phone, Facebook link, start
      date, plan preset 1/3/6/12) → computed expiry → member list with
      status chips.
- [ ] Task 4: Expiring Soon section — status logic (Valid/ExpiringSoon/
      Expired, ≤7 days), dedicated page sorted soonest first, boundary
      tests.
- [ ] Task 5: Member actions — renew (extend by plan length), edit
      contact, delete.
- [ ] Task 6: Search — filter members by name or contact number.

### Checkpoint: Core Features
- [ ] Full add → list → expiring-soon → renew flow works end to end.

### Phase 3: Polish & Ship
- [ ] Task 7: Branding — Xtreme Gym Marikina Heights logo + palette
      (pending logo decision), applied across pages.
- [ ] Task 8: Deploy — Turso DB provisioned, env vars set, `vc --prod`,
      verify from two devices.

### Checkpoint: Complete
- [ ] All acceptance criteria met; live URL shared with staff.

## Risks and Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| `vercel_runtime` adapter quirks | Med | Smoke-test hello route locally with `vercel dev` first |
| Turso free-tier limits | Low | Fine for a few staff; schema is tiny |
| Date math edge cases (month overflow) | Med | `checked_add_months` + boundary unit tests |
| Logo unavailable (FB blocked) | Low | Fall back to a designed gym-style mark |

## Open Questions
- Logo: owner-provided image, or design one? (asked before Task 7)
