# Renew With a Different Plan — Design (short)

Date: 2026-12-21 · Status: approved in conversation

## Intent

Renewing a membership currently repeats the member's existing plan. On renewal, an
admin or staff member should be able to choose any plan (presets 1 / 3 / 6 / 12 months
or custom months 1–60 / days 1–365), and the chosen plan becomes the member's plan going
forward.

## Decisions

- **Plan change is stored (A):** on renewal the member's `plan_months` / `plan_unit`
  become the newly chosen values, so the Plan column, expiry and future renewals use the
  new plan. No schema change.
- **Expiry base:** the new expiry is the member's current `expiry_date` plus the chosen
  length/unit (same stacking as today; even if already expired). `start_date` is untouched.
- **UI — dedicated renew page (1):** the row's Renew button becomes a link to
  `GET /members/{id}/renew`, a small page matching Edit Member: member name, current plan
  and expiry, the same plan picker used by Add Member (presets + Custom number/unit), a
  note that expiry stacks from the current expiry, and "Renew membership".
- **POST `/members/{id}/renew`** takes `plan_months`, `plan_length`, `plan_unit`, reuses
  the existing plan parsing/validation, and on error re-renders the page with the message
  and entered values preserved. On success updates expiry + plan and redirects
  `/?msg=Member+renewed`. Missing or pending (`pending = 1`) rows redirect `/` with no
  change (pending rows stay un-renewable).
- **Access:** signed-in users (admin or staff), same as today's renew.
- **DB:** replace `db::renew(conn, id)` with `db::renew(conn, id, length, unit) -> bool`
  updating `expiry_date` by `length` in `unit`, `plan_months = length`, `plan_unit = unit`
  where `id = ? AND pending = 0`.
- **Views:** extract the add form's plan picker into one helper used by both Add Member
  and Renew Member; existing JS toggle and validation/error styling apply. Row action
  loses its confirm dialog (the page itself is the confirmation step).

## Non-goals

- No plan-change history/audit log, proration or pricing.
- No editing plan length on the plain Edit Member page.
- No change to approval queue, digest, login or storage.

## Approaches considered

- **Renew page (chosen)** vs plan picker inside a table dialog vs expandable inline row:
  the page reuses the Add/Edit pattern, needs no per-row JS, works without JS/mobile.
- **Store new plan (chosen)** vs one-off extension keeping the old plan label: the member
  changed plan, so the record should reflect it.

## Tests

- `db::renew` months and days: extends from existing expiry and updates plan fields;
  pending row unchanged/returns false.
- `parse_plan` reuse: existing preset/custom/bad-input tests still cover renew parsing.
- Browser: renew page renders current plan/expiry, custom 45 days updates label and expiry
  (+45 days from old expiry), preset change, error keeps values, pending row redirects
  without change, renew link replaces dialog button, mobile/reduced motion untouched.
