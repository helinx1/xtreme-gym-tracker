# Renew With a Different Plan Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (native) or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Renewing a member opens a dedicated page where the renewer picks any plan (1/3/6/12 months or custom 1–60 months / 1–365 days); expiry extends from the current expiry by the chosen plan and the member's stored plan becomes that plan.

**Architecture:** `db::renew(conn, id, length, unit)` updates `expiry_date`, `plan_months`, `plan_unit` for approved rows. `views::plan_picker` is extracted from `add_form` and reused by a new `views::renew_form` page. `main::renew_form` (GET) and `main::renew` (POST) share `/members/{id}/renew`; `parse_plan` is refactored to take the three plan strings so both create and renew reuse it.

**Tech Stack:** Rust, axum, maud, libsql (no new dependencies).

**Spec:** `docs/superpowers/specs/2026-12-21-renew-plan-change-design.md`

## Global Constraints

- No schema change, no new crates.
- Renewal expiry base = the member's current `expiry_date`; `start_date` is untouched.
- Chosen plan replaces `plan_months` / `plan_unit`; bounds months 1..=60, days 1..=365; presets 1/3/6/12.
- Only `pending = 0` rows can be renewed; missing/pending rows redirect `/` with no change.
- Signed-in admin or staff may renew (existing access).
- Existing 20 tests keep passing; new behavior is TDD (failing test first).

## Review Focus

- Expired member renewed: expiry stacks from the stored (past) expiry_date, not today.
- Tampered POST plan fields (unknown unit, 0/61 months, 366 days, non-numeric, missing): error page with preserved values, DB unchanged.
- Pending row via GET or POST `/members/{id}/renew`: redirect `/`, row untouched (still pending).
- Non-existent id: redirect `/`, no panic; logged-out request: redirect `/login`.
- Default selection on GET: repeats the member's current plan (preset stays preset; custom plan shows Custom with its length/unit pre-filled).

---

### Task 1: DB renew with plan

**Files:**
- Modify: `src/db.rs`
- Test: `src/db.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Produces: `pub async fn renew(conn: &Conn, id: i64, length: u32, unit: PlanUnit) -> Result<bool, DbError>` — `UPDATE members SET expiry_date = date(expiry_date, '+' || ?2 || CASE WHEN ?3 = 'days' THEN ' days' ELSE ' months' END), plan_months = ?2, plan_unit = ?3 WHERE id = ?1 AND pending = 0` with `params![id, length as i64, unit.as_str()]`; returns `rows_changed > 0`.

**Tests (write first, then run `cargo test -q` → FAIL):**
- Update `renew_extends`: `renew(&conn, id, 1, PlanUnit::Months)` keeps 2026-03-01.
- Update `day_plan_renews_in_days` and `pending_cannot_be_edited_renewed_or_deleted` to the new signature (`renew(&conn, id, 1, PlanUnit::Months)` in the pending test).
- `renew_changes_plan`: add approved 3 months from 2026-01-01 (expiry 2026-04-01); `renew(&conn, id, 45, PlanUnit::Days)` returns true; member now expiry 2026-05-16, `plan_text() == "45 days"`, `plan_unit == PlanUnit::Days`, `plan_length == 45`.
- `renew_false_for_pending_and_missing`: pending row `renew(&conn, pending_id, 1, PlanUnit::Months)` → false, pending expiry unchanged; `renew(&conn, 99999, 1, PlanUnit::Months)` → false.

- [ ] **Step 1: Write tests; Step 2: `cargo test -q` (FAIL).**
- [ ] **Step 3: Implement `db::renew`.**
- [ ] **Step 4: `cargo test -q` → PASS.**
- [ ] **Step 5: Commit** `feat: renew extends expiry by a chosen plan and updates the member's plan`.

### Task 2: Shared plan picker, renew page, handlers, routes

**Files:**
- Modify: `src/views.rs`, `src/main.rs`
- Test: `src/views.rs`, `src/main.rs` tests

**Interfaces:**
- `views::plan_picker(plan: &str, length: &str, unit: &str) -> Markup`: label "Plan length" + `.plan-choices` radios `1/3/6/12/custom` checked per `plan` + `.plan-custom#plan-custom` (`hidden[plan != "custom"]`) with number input `#plan_length name="plan_length" value=length` and `select#plan_unit` options months/days selected per `unit`. `add_form` renders `plan_picker(&v.plan, &v.plan_length, &v.plan_unit)`.
- `views::default_plan_selection(m: &Member) -> (String, String, String)`: `(plan, length, unit)` — preset `Months` 1/3/6/12 → `(n.to_string(), String::new(), "months")`; otherwise `("custom", n.to_string(), m.plan_unit.as_str().to_string())`.
- `views::renew_form(error: Option<&str>, m: &Member, plan: &str, length: &str, unit: &str) -> Markup`: card with error (`role="alert"`), `form method="post" action=(format!("/members/{}/renew", m.id))`, current status line showing `m.plan_text()` and `m.expiry_date.format("%b %d, %Y")`, `plan_picker(plan, length, unit)`, hint "New expiry is calculated from the current expiry date.", submit "Renew membership" + `a.btn.ghost href="/"` "Cancel".
- `views::member_table`: replace the renew `form.inline` confirm with `a.btn href=(format!("/members/{}/renew", m.id)) { "Renew" }`.
- `main::NewMember` unchanged; `main::parse_plan(plan_months: &str, plan_length: &str, plan_unit: &str) -> Result<(u32, models::PlanUnit), &'static str>`; `create` calls `parse_plan(&form.plan_months, &form.plan_length, &form.plan_unit)`.
- `#[derive(Deserialize)] struct RenewMember { #[serde(default)] plan_months: String, #[serde(default)] plan_length: String, #[serde(default)] plan_unit: String }`.
- `async fn renew_form(State, headers, Path<i64>) -> Response`: auth (else `/login`); `db::get` None or `pending` → redirect `/`; else page "Renew Member" (nav `members`) rendering `renew_form(None, &m, ..default_plan_selection(&m))`.
- `async fn renew(State, headers, Path<i64>, Form<RenewMember>) -> Response`: auth (else `/login`); `db::get` None or `pending` → redirect `/`; `parse_plan(&form.plan_months, &form.plan_length, &form.plan_unit)`: `Err(msg)` → status 200 page "Renew Member" rendering `renew_form(Some(msg), &m, &form.plan_months, &form.plan_length, &form.plan_unit)`; `Ok((len, unit))` → `let _ = db::renew(&st.conn, id, len, unit).await;` redirect `/?msg=Member+renewed`.
- Route: `.route("/members/{id}/renew", get(renew_form).post(renew))`.

**Tests (write first, then FAIL):**
- `views::tests::renew_form_defaults_and_marks_choice`: `Member` preset 3 months → `default_plan_selection` yields `("3", "", "months")`; renew_form for a 45-day member shows `45 days` current label, custom checked, `value="45"`, days selected; no `"false"` / `checked="true"` strings; error + values preserved on `renew_form(Some("e"), .., "custom", "400", "days")`.
- `main::tests`: update `parse_plan` calls to `parse_plan("6", "", "")` etc.; add `renew_plan_change_parse_and_reject`: `("custom","45","days")` Ok, `("1","","")` Ok, `("custom","400","days")` Err, `("","","")` Err.

**Verification steps:**
- [ ] **Step 1: Write tests; Step 2: `cargo test -q` (FAIL).**
- [ ] **Step 3: Implement views + handlers + routes.**
- [ ] **Step 4: `cargo test -q` → PASS.**
- [ ] **Step 5: Browser/HTTP verification** (`PORT=3101`, fresh temp `MEMBERS_DB`): admin login; add member 3 months start 2026-12-21 (expires Mar 21, 2027); members table shows Renew link `/members/{id}/renew` and no renew confirm form; GET renew shows "3 months" + "Mar 21, 2027" and preset 3 checked; POST renew custom 45 days → banner "Member renewed", table label "45 days", expiry `date('2027-03-21','+45 days')` = May 05, 2027, valid status; GET renew again defaults to Custom 45 days; POST renew preset 1 month → expiry Jun 05, 2027, label "1 month"; POST invalid 400 days → status 200 error "1 to 365 days", values preserved, no change; staff signs in and renews a member successfully; pending row GET/POST renew → redirect `/`, still pending unchanged; logged-out GET renew → `/login`; missing id → `/`; expired member test via old start date.
- [ ] **Step 6: Commit** `feat: renew members with any plan via renew page`.

## Checkpoint

- [ ] `cargo test -q` green (existing 20 + new tests).
- [ ] Renewing updates plan + expiry from current expiry; pending/missing/logged-out paths unchanged.
