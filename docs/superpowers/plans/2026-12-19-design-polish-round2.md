# Design Polish Round 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Favicon/PWA icon, stat cards as filters, page headings, and renew confirmation — the last mile of finish on the V1 UI.

**Architecture:** Four small view-layer changes in `src/views.rs` + one filter branch in `main.rs::index`. No new dependencies, no JS framework.

**Tech Stack:** Rust, maud, existing CSS.

**Spec:** `docs/superpowers/specs/2026-12-19-gym-tracker-v2-design.md` §4

## Global Constraints

- Server-rendered maud only; inline SVG `data:` URI for the favicon (SVG favicons supported by modern Chrome; PNG deferred — note in README).
- Stat-card filter via query param `/?status=valid|expiring|expired`; unknown/missing status = all members (existing `q` search composes with it).
- Heading order: one `h1` (header), one `h2` per page body.
- Renew confirm via `onclick="return confirm('Renew this member?')"` attribute on the existing form button.

## Review Focus

- `status=all` or garbage value must show all members, not empty list — test pins.
- Search + status filter together: both apply (AND).
- Favicon `data:` URI quoting inside maud `content` attribute — must not break the `style` inlining or HTML-escape the quotes; verify rendered `<link>` in curl.
- Confirm attribute: with JS disabled, renew must still work (confirm returns true path irrelevant — no-JS submits without prompt; that is acceptable, no regression).
- Mobile 390px: filter active card needs a visible selected state matching `.active` nav styling.

---

### Task 1: Favicon + manifest

**Files:**
- Modify: `src/views.rs` (`page()` head: `<link rel="icon" href="data:image/svg+xml,..."` reusing the header badge SVG circles/XGM; `<link rel="manifest" href="/manifest.json"`)
- Create: `src/main.rs` route `GET /manifest.json` returning minimal JSON `{ "name": "Xtreme Gym Tracker", "short_name": "XGM", "display": "standalone", "icons": [{ "src": "<same data: or /icon.svg>", "sizes": "any" }] }`

- [ ] **Step 1: Add favicon + manifest links and route; `cargo build` clean.**
- [ ] **Step 2: Manual verify** — curl `/` shows `<link rel="icon"`; curl `/manifest.json` returns JSON; screenshot tab shows badge icon.
- [ ] **Step 3: Commit** `git commit -m "feat: favicon + manifest"`

### Task 2: Stat cards as filters

**Files:**
- Modify: `src/views.rs` (`stat_cards(total, valid, soon, expired, active_status: Option<&str>)` — each card becomes an `<a>` to `/?status=...`, active one gets `.active` class)
- Modify: `src/main.rs` (`index` reads `status` param, filters after search; CSS `.stat a.active` selected style in views CSS)
- Test: unit testable filter fn `pub fn status_matches(m: &Member, s: Option<&str>) -> bool` in `src/models.rs`

- [ ] **Step 1: Write failing tests** — `status_matches` valid/expiring/expired/None/garbage cases.
- [ ] **Step 2: Run** FAIL.
- [ ] **Step 3: Implement filter fn + view links + handler filter (compose with `q`).**
- [ ] **Step 4: Run tests** PASS; manual: click each card, URL + list match, selected card highlighted.
- [ ] **Step 5: Commit**

### Task 3: Page headings + renew confirm

**Files:**
- Modify: `src/views.rs` (each body view opens with `h2`; renew button gains confirm attribute)

- [ ] **Step 1: Add `h2` to members/expiring/add/edit/staff/password bodies; add confirm attr to renew.**
- [ ] **Step 2: Manual verify** — each page has one h2; renew prompts.
- [ ] **Step 3: Commit** `git commit -m "feat: design polish round 2"`
- [ ] **Step 4: Screenshots at 1440 + 390 via shoot.mjs; check mobile filter states; then deploy.**
