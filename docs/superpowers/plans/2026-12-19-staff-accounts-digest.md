# Staff Accounts + Weekly Digest Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Multiple staff logins with an admin-only account manager, plus a weekly expiring-soon email digest via Vercel cron.

**Architecture:** `users` gains `role` column; admin can create staff accounts at `/account/staff`; a cron-guarded `GET /cron/digest` emails the Expiring-Soon list via Resend HTTP API when env is set, logs otherwise. Assumes Storage (Turso) plan landed; builds on Security plan's `change_password`.

**Tech Stack:** Rust, axum, ureq (one HTTP POST), Resend API.

**Spec:** `docs/superpowers/specs/2026-12-19-gym-tracker-v2-design.md` §2

## Global Constraints

- Both roles do all member CRUD; only `admin` may open `/account/staff` (create username+password staff accounts) — non-admin gets 404/redirect to `/`.
- Seed: existing admin row gets `role='admin'` via migration `ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'staff'` then set admin; new users default `staff`.
- Digest: weekly Monday 08:00 PHT cron in `vercel.json` calling `/cron/digest`; endpoint verifies `Authorization: Bearer $CRON_SECRET` (compare with env `CRON_SECRET`); unset env → log line, 200 empty; email via Resend `POST https://api.resend.com/emails` with `RESEND_API_KEY` + `DIGEST_EMAIL`; failure = 500 with logged error, never retried loop.
- Digest content: Expiring-Soon members sorted soonest-first, name + expiry date + days left, plain text.

## Review Focus

- Staff account created by admin with weak password: enforce same rules as change-password? Spec silent — accept any non-empty ≥ 8? Plan pins: require ≥ 8 chars, test pins it (spec silence is not permission for empty password).
- Digest email when list empty: send "nothing expiring" or skip send entirely — pin: skip send, log "empty digest", 200.
- Cron secret missing header: 401, not 500.
- Role downgrade path: admin cannot delete own account via staff manager; test pins (delete admin row impossible from UI).
- Two admins? Seeded single admin; staff manager lists users; deleting the only admin blocked by db check `COUNT(role='admin') > 1`.

---

### Task 1: Role column + staff manager page

**Files:**
- Modify: `src/db.rs` (`AUTH_SCHEMA` role column + migration, `create_staff(conn, username, password) -> Result<bool>` false on duplicate, `list_users(conn) -> Vec<(username, role)>`, `delete_user(conn, username) -> Result<bool>` false if last admin or unknown)
- Modify: `src/main.rs` routes `GET/POST /account/staff` admin-gated; `current_user` returns username only — add `current_role(&db, headers) -> Option<String>`
- Modify: `src/views.rs` staff page markup (table + form)
- Test: `src/db.rs` tests

- [ ] **Step 1: Write failing tests** — create_staff duplicate false; delete_user last admin false; role defaults staff; seeded admin role admin after migration on old-shaped table.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement db functions + migration.**
- [ ] **Step 4: Run tests** PASS.
- [ ] **Step 5: Wire routes/gating/views; manual: admin sees page, staff gets redirect.**
- [ ] **Step 6: Commit** `git commit -m "feat: staff accounts"`

### Task 2: Weekly digest endpoint

**Files:**
- Create: `src/digest.rs` (`send_digest(conn, resend_key, digest_email) -> Result<()>`, builds plain-text body from Expiring-Soon list)
- Modify: `src/main.rs` route `GET /cron/digest` checking `Authorization` header against env `CRON_SECRET`; `vercel.json` cron `"crons": [{"path": "/cron/digest", "schedule": "0 8 * * 1"}]` (UTC 00:00 Mon = 08:00 PHT; pin exact string at deploy)
- Test: unit test digest.rs with fake members — empty list skips send; body contains name/date/days.

**Interfaces:**
- Produces: `pub async fn digest_body(members: &[Member]) -> String` pure; `send_email(to, subject, body) -> Result<()>` using ureq POST to Resend.

- [ ] **Step 1: Write failing tests** for body/skip-empty.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement digest.rs.**
- [ ] **Step 4: Run tests** PASS.
- [ ] **Step 5: Wire route + cron + env (`RESEND_API_KEY`, `DIGEST_EMAIL`, `CRON_SECRET` via vercel env add); manual curl with/without secret.**
- [ ] **Step 6: Commit** `git commit -m "feat: weekly digest"`
