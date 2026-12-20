# Staff Submissions Need Admin Approval + Custom Plan Length — Design

Date: 2026-12-21 · Status: approved in conversation

## Intent

Members added by a `staff` account must be approved by an admin before they enter the members
database. Admin-added members are live immediately. When adding a member, the plan length can also
be a custom number of months or days.

## Decisions

- **Approval gate:** staff submission is stored with `pending = 1`; it is not a member until approved.
  Admin add → `pending = 0`, live immediately, banner "`<Name>` added". Staff add → banner
  "`<Name>` submitted for admin approval".
- **Dates:** expiry is computed at submit from the staff-entered start date; approval never shifts dates.
- **Visibility:** pending rows never appear in stats, search, member table, "Expiring in the next 7
  days", `/expiring`, nav badge or `/cron/digest`. `db::list()` (approved only) is the single display
  read; `db::list_pending()` is the only other reader.
- **Admin queue:** "Pending approval (N)" section at the top of the members page (`/`), admin only,
  omitted when empty. Columns: Name, Contact, Start, Plan, Submitted by, Actions: Approve (direct POST)
  and Reject (existing `<dialog>` confirm via `data-confirm`, deletes the pending row).
- **Admin only:** `POST /members/{id}/approve` and `POST /members/{id}/reject`; non-admin (or logged
  out) redirects to `/` (logged out → `/login`). Approve/reject only touch rows with `pending = 1`
  (idempotent no-op otherwise).
- **Pending rows are not editable:** `edit`, `renew`, `delete` on a pending row do nothing (handlers
  redirect `/`); `renew`, `delete`, `update_contact` in the DB layer also filter `pending = 0`.
- **Staff never see the queue** — only the banner after submitting.
- **Plan length:** presets 1 / 3 / 6 / 12 months plus **Custom** = number + unit.
  - `months`: 1..=60, calendar-month expiry (chrono `checked_add_months`).
  - `days`: 1..=365, plain day expiry.
  - Renew reuses the stored unit + length. Plan text: "1 month", "3 months", "1 day", "45 days".
  - The add form re-renders with the entered values when validation fails.
- **Storage:** same `members` table; idempotent `ALTER TABLE` migrations add
  `plan_unit TEXT NOT NULL DEFAULT 'months'`, `pending INTEGER NOT NULL DEFAULT 0`,
  `requested_by TEXT NOT NULL DEFAULT ''`. The existing `plan_months` column keeps holding the count
  (legacy name); the Rust field is `plan_length`.

## Non-goals

- No archive of rejected requests (reject deletes the row).
- No notification email/push for pending requests.
- No plan-length editing on existing members; no pending count in the nav.
- No change to login, staff accounts, digest scheduling or storage configuration.

## Interfaces

- `models::PlanUnit { Months, Days }` with `parse(&str) -> Option<Self>` and `as_str(&self) -> &'static str`.
- `models::expiry(start: NaiveDate, length: u32, unit: PlanUnit) -> NaiveDate`.
- `models::validate_plan(unit: PlanUnit, length: u32) -> Result<(), &'static str>`.
- `models::validate_member(name: &str, phone: &str) -> Result<(), &'static str>` (drops the plan check).
- `Member` gains `plan_length: u32`, `plan_unit: PlanUnit`, `pending: bool`, `requested_by: String`
  and `plan_text(&self) -> String`.
- `db::add(conn, name, phone, facebook, start, plan_length, plan_unit, pending, requested_by) -> Result<i64, DbError>`.
- `db::list(conn) -> Vec<Member>` (approved only), `db::list_pending(conn) -> Vec<Member>`,
  `db::approve(conn, id) -> Result<bool, DbError>`, `db::reject(conn, id) -> Result<bool, DbError>`.
- `NewMember { name, phone, facebook, start_date, plan_months: String, plan_length: String, plan_unit: String }`.
- `main::parse_plan(&NewMember) -> Result<(u32, PlanUnit), &'static str>`.
- `views::AddFormValues` + `views::add_form(error: Option<&str>, today: &str, v: &AddFormValues) -> Markup`.
- `views::pending_table(list: &[Member]) -> Markup`.
- Routes `POST /members/{id}/approve`, `POST /members/{id}/reject`.

## Approaches considered

- **A (chosen): `pending` flag on `members`.** One table, one `Member` type, approve is an
  `UPDATE pending = 0`, existing rows default approved. Smallest diff; leak risk is controlled because
  every display read goes through `db::list()`.
- **B: separate `pending_members` table.** Pending rows physically cannot leak, but duplicates the
  columns/struct and changes IDs during approval.

## Risks

- Pending rows leaking into stats/digest: `db::list()` filters `pending = 0`; test-pinned.
- Legacy DB without the new columns: idempotent `ALTER TABLE` in `db::open`, migration test.
- Production uses the ephemeral `/tmp` DB (no Turso env): pre-existing, unchanged by this work.
