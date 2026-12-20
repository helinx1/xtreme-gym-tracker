# Approvals + Custom Plan Length Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (native) or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Staff-added members stay pending until an admin approves them; admins add directly; plan length can be any 1–60 months or 1–365 days.

**Architecture:** One `members` table with `pending`, `requested_by`, `plan_unit` added via idempotent `ALTER TABLE`. `db::list()` returns approved members only; `db::list_pending()` feeds an admin-only queue on the members page. Handlers gate approve/reject on `is_admin_role`. Plan length is `(length: u32, unit: PlanUnit)`.

**Tech Stack:** Rust, axum, maud, libsql (no new dependencies).

**Spec:** `docs/superpowers/specs/2026-12-21-approvals-custom-plans-design.md`

## Global Constraints

- Rust edition/toolchain as configured; no new crates.
- Only `admin` may approve or reject; non-admin POST redirects to `/`, logged-out to `/login`.
- Pending rows (`pending = 1`) never appear in `db::list()`; approve/reject/delete/renew/update_contact SQL filters `pending` appropriately.
- Custom plan bounds: months 1..=60, days 1..=365. Presets stay 1/3/6/12 months.
- Existing 8 tests keep passing; new behavior is TDD (failing test first).

## Review Focus

- Unknown/forged `plan_unit` or non-numeric/out-of-range custom length → validation error, no panic, no insert.
- Pending row hit through `/members/{id}/edit`, `/edit` POST, `/renew`, `/delete` → no change (redirect `/`), row still pending.
- Staff forged `/members/{id}/approve` or `/reject` → redirect `/`, row unchanged.
- Legacy DB (old 7-column `members` table) → migrates and old rows read as approved, months.
- `renew` on a day plan appends days, not months.

---

### Task 1: Models — PlanUnit, expiry units, validation, Member fields

**Files:**
- Modify: `src/models.rs`
- Test: `src/models.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Produces: `pub enum PlanUnit { Months, Days }` (`parse`, `as_str`, `Debug, Clone, Copy, PartialEq`),
  `pub fn expiry(start: NaiveDate, length: u32, unit: PlanUnit) -> NaiveDate`,
  `pub fn validate_plan(unit: PlanUnit, length: u32) -> Result<(), &'static str>`,
  `pub fn validate_member(name: &str, phone: &str) -> Result<(), &'static str>`,
  `Member { id, name, phone, facebook, start_date, plan_length: u32, plan_unit: PlanUnit, expiry_date, pending: bool, requested_by: String }` with `plan_text(&self) -> String`.

**Tests (write first, then run `cargo test -q` → FAIL):**
- `plan_expiry_units`: `expiry(2026-01-31, 1, Months) == 2026-02-28`; `expiry(2026-01-31, 45, Days) == 2026-03-17`; `expiry(2026-01-31, 18, Months) == 2027-07-31`.
- `plan_validation`: months 0 and 61 err, 1 and 60 ok; days 0 and 366 err, 45 and 365 ok; `PlanUnit::parse("days") == Some(Days)`, `parse("weeks") == None`.
- `plan_text`: `Months 1` → "1 month", `Months 3` → "3 months", `Days 1` → "1 day", `Days 45` → "45 days".
- Update `expiry_math` to pass `PlanUnit::Months`; keep `status_boundaries`, `url_normalization`, `expiry_math`.

- [ ] **Step 1: Write tests; Step 2: run `cargo test -q` (FAIL).**
- [ ] **Step 3: Implement `PlanUnit`, `expiry`, `validate_plan`, `validate_member`, `Member` fields + `plan_text`.**
- [ ] **Step 4: `cargo test -q` → PASS.**
- [ ] **Step 5: Commit** `feat: plan units and validation (months or days)`.

### Task 2: DB — migrations, pending lifecycle, plan units, renew by unit

**Files:**
- Modify: `src/db.rs`
- Test: `src/db.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `PlanUnit`, `expiry(start, length, unit)`, `Member` fields.
- Produces:
  - `SCHEMA` gains `plan_unit TEXT NOT NULL DEFAULT 'months'`, `pending INTEGER NOT NULL DEFAULT 0`, `requested_by TEXT NOT NULL DEFAULT ''`; private `async fn migrate(conn: &Conn)` runs `ALTER TABLE members ADD COLUMN ...` (errors ignored), called from `open`.
  - `pub async fn add(conn: &Conn, name: &str, phone: &str, facebook: &str, start: NaiveDate, plan_length: u32, plan_unit: PlanUnit, pending: bool, requested_by: &str) -> Result<i64, DbError>`.
  - `pub async fn list(conn: &Conn) -> Result<Vec<Member>, DbError>` → `WHERE pending = 0 ORDER BY expiry_date ASC`.
  - `pub async fn list_pending(conn: &Conn) -> Result<Vec<Member>, DbError>` → `WHERE pending = 1 ORDER BY id ASC`.
  - `pub async fn approve(conn: &Conn, id: i64) -> Result<bool, DbError>` → `UPDATE members SET pending = 0 WHERE id = ?1 AND pending = 1`, `Ok(rows_changed > 0)`.
  - `pub async fn reject(conn: &Conn, id: i64) -> Result<bool, DbError>` → `DELETE FROM members WHERE id = ?1 AND pending = 1`, `Ok(rows_changed > 0)`.
  - `renew` → `date(expiry_date, '+' || plan_months || CASE WHEN plan_unit = 'days' THEN ' days' ELSE ' months' END) WHERE id = ?1 AND pending = 0`.
  - `delete` → `WHERE id = ?1 AND pending = 0`; `update_contact` → `WHERE id = ?4 AND pending = 0`.
  - `get`/`list`/`list_pending` map columns `(id, name, phone, facebook, start_date, plan_months, plan_unit, expiry_date, pending, requested_by)` via a shared `fn member_from_row(row: &libsql::Row) -> Result<Member, DbError>`.

**Tests (write first, then FAIL):**
- Update `add_and_list`, `renew_extends` for the new `add` signature.
- `pending_hidden_until_approved`: add pending (`requested_by = "staff1"`) → `list()` empty, `list_pending()` has it with `requested_by == "staff1"`, `pending == true`; `approve` → true; `list()` has it, `list_pending()` empty; second `approve` → false.
- `reject_only_pending`: pending row + approved row; `reject(pending)` → true and gone from both lists; `reject(approved)` → false, approved row still in `list()`.
- `day_plan_renews_in_days`: add `start 2026-01-01`, `45 Days`, approved → expiry `2026-02-15`; `renew` → `2026-04-01`.
- `legacy_members_table_migrates`: after `open(":memory:")`, drop `members`, recreate the old 7-column table, insert `('Old','2026-01-01',3,'2026-04-01')`, call `migrate(&conn)`; `list()` returns "Old" with `pending == false`, `plan_unit == PlanUnit::Months`, `plan_length == 3`.

- [ ] **Step 1: Write tests; Step 2: `cargo test -q` (FAIL).**
- [ ] **Step 3: Implement schema/migrate/add/list/list_pending/get/approve/reject/renew/delete/update_contact.**
- [ ] **Step 4: `cargo test -q` → PASS.**
- [ ] **Step 5: Commit** `feat: pending members and custom plan units in storage`.

### Task 3: Views + handlers — custom plan form, pending queue, approval routes

**Files:**
- Modify: `src/views.rs`, `src/main.rs`
- Test: `src/main.rs` (`#[cfg(test)] mod tests` for `parse_plan`)

**Interfaces:**
- `views::AddFormValues { name, phone, facebook, start_date, plan, plan_length, plan_unit }` with `impl Default` (`plan: "3"`, `plan_unit: "months"`, rest empty).
- `views::add_form(error: Option<&str>, today: &str, v: &AddFormValues) -> Markup`: radios `name="plan_months"` values `1,3,6,12,custom` (checked from `v.plan`), custom row `#plan-custom` with `input#plan_length name="plan_length" type="number" min="1"` and `select#plan_unit name="plan_unit"` (`months`/`days`), value preserved; start date falls back to `today` when `v.start_date` empty.
- `views::pending_table(list: &[Member]) -> Markup` (empty markup when `list` is empty): heading "Pending approval (N)", columns Name, Contact, Start, Plan (`plan_text()`), Submitted by, Actions → `POST /members/{id}/approve` "Approve", `POST /members/{id}/reject` with `data-confirm="Reject {name}'s membership request?" data-ok="Reject"` ghost.
- `views::member_table`: Plan cell and renew confirm use `m.plan_text()`; renew confirm `Renew {name} for another {plan_text}?`.
- JS: plan radio toggle (`#plan-custom` hidden + its inputs disabled unless `custom` selected, focus `#plan_length` on select) runs before the dialog init; dialog behavior unchanged.
- CSS: `.plan-custom { margin-top:10px; }`, `.plan-custom-row { display:flex; gap:8px; }`, `.plan-custom-row input { flex:1; }`, `.plan-custom-row select { width:auto; min-width:120px; }`, `.pending { margin-bottom:16px; }`.
- `main.rs`: `NewMember { name, phone, facebook, start_date, plan_months: String, plan_length: String, plan_unit: String }`; `parse_plan(&NewMember) -> Result<(u32, PlanUnit), &'static str>`; `create` validates name/phone + plan (re-render form with values, status 200, on error), inserts `pending = !is_admin`, `requested_by = &user`, redirects `/?msg=<Name>+added` or `/?msg=<Name>+submitted+for+admin+approval`.
- `index`: loads `list_pending()` for admins and renders `pending_table` between the heading/banner and the stat cards.
- `approve`/`reject` handlers + routes `POST /members/{id}/approve`, `POST /members/{id}/reject`; admin-gated; banners "Member approved" / "Request rejected" / "Nothing to approve" / "Nothing to reject".
- `edit_form`, `edit_post`, `renew` redirect `/` when the target row is pending or missing.

**Tests (write first, then FAIL):**
- `preset_plan_parses`: `parse_plan(radio "6")` → `Ok((6, Months))`.
- `custom_plan_parses`: `("custom","45","days")` → `Ok((45, Days))`; `("custom","18","months")` → `Ok((18, Months))`.
- `custom_plan_rejects_bad_input`: `("custom","0","days")`, `("custom","400","days")`, `("custom","abc","months")`, `("custom","5","weeks")`, `("custom","5","")`, `("","","")` all `Err`.

- [ ] **Step 1: Write `parse_plan` tests; Step 2: `cargo test -q` (FAIL).**
- [ ] **Step 3: Implement views + handlers + routes + JS/CSS.**
- [ ] **Step 4: `cargo test -q` → PASS.**
- [ ] **Step 5: Browser verification** (local `cargo run`, `PORT=3100`): staff add 45 days → banner + absent from stats/list; admin sees queue → approve → visible "45 days"; staff add → admin reject via dialog → gone; staff forged approve POST → no change; admin add direct; invalid custom length → form preserved with error; 1440 + 390px; reduced motion.
- [ ] **Step 6: Commit** `feat: staff submissions need admin approval; custom plan length`.

## Checkpoint

- [ ] `cargo test -q` green (existing 8 + new tests).
- [ ] No pending row visible to `db::list()` callers (stats, search, expiring, digest).
- [ ] Only `admin` can approve/reject; pending rows can't be edited/renewed/deleted via member routes.
