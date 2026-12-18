# Task List: Xtreme Gym Membership Tracker

## Task 1: Scaffold
- [x] Task: Cargo project with axum + vercel_runtime entry, hello route
- Acceptance: `vercel dev` serves a hello page at localhost:3000
- Verify: manual browser check; `cargo build` succeeds
- Files: Cargo.toml, api/axum.rs, src/lib.rs, vercel.json
- Size: S

## Task 2: DB layer
- [x] Task: Turso/local-SQLite connection + members schema + add/list queries
- Acceptance: add_member + list_members work against a local SQLite file; in-memory tests pass
- Verify: `cargo test`
- Files: src/db.rs, tests/db.rs
- Size: M

## Task 3: Add-member flow
- [x] Task: form â†’ POST â†’ member list with computed expiry + status chips
- Acceptance: adding "Juan, 0917..., fb link, 3 months" shows expiry = start + 3 months
- Verify: `cargo test` + manual form submit
- Files: src/main routes, src/views.rs
- Size: M

## Task 4: Expiring Soon section
- [x] Task: status logic + dedicated page (â‰¤7 days, soonest first)
- Acceptance: member expiring in 7 days shows ExpiringSoon; 8 days shows Valid; expired shows Expired
- Verify: unit tests for status_for boundaries; manual page check
- Files: src/models.rs, src/views.rs, tests
- Size: S

## Task 5: Member actions
- [x] Task: renew / edit / delete
- Acceptance: renew extends expiry by plan length; edit updates contact; delete removes row
- Verify: `cargo test` + manual
- Files: src/db.rs, routes, src/views.rs
- Size: M

## Task 6: Search
- [x] Task: filter by name or contact number
- Acceptance: search "juan" or "0917" filters the list correctly
- Verify: `cargo test` + manual
- Files: src/db.rs, routes, src/views.rs
- Size: S

## Task 7: Branding
- [x] Task: Xtreme Gym Marikina Heights logo + palette across pages
- Acceptance: header/logo visible on all pages; palette consistent
- Verify: manual visual check
- Files: src/views.rs, static assets
- Size: M

## Task 8: Deploy
- [x] Task: provision Turso, set env vars, `vc --prod`, verify live
- Acceptance: deployment URL works; two devices see the same data
- Verify: manual from two devices
- Files: vercel.json, env config
- Size: S

