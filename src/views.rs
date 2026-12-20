use crate::models::{normalize_url, Member, Status};
use maud::{html, Markup, PreEscaped, DOCTYPE};

pub const CSS: &str = r#"
:root { --bg:#131318; --card:#1c1c24; --text:#f4f4f5; --muted:#a0a4ae; --accent:#9b2233; --line:#2a2a34; --m-in:150ms; --m-press:90ms; --m-close:120ms; --m-slide:240ms; --m-ease:cubic-bezier(.2,.8,.2,1); --m-ease-enter:cubic-bezier(.22,1,.36,1); }
* { box-sizing:border-box; }
body { margin:0; font-family:system-ui,Segoe UI,sans-serif; background:var(--bg); color:var(--text); font-size:16px; line-height:1.45; }
header { background:var(--card); padding:16px 24px; border-bottom:3px solid var(--accent); display:flex; align-items:center; gap:16px; }
header .logo { width:64px; height:64px; flex-shrink:0; }
header h1 { margin:0; font-size:22px; letter-spacing:.5px; }
header .tag { margin:4px 0 0; color:var(--muted); font-size:13px; }
nav { padding:12px 24px; display:flex; gap:12px; align-items:center; flex-wrap:wrap; }
nav a { color:var(--text); text-decoration:none; padding:10px 14px; border-radius:8px; background:var(--card); font-size:14px; min-height:44px; display:inline-flex; align-items:center; transition:background-color var(--m-in) var(--m-ease); }
nav a:hover { background:var(--accent); }
nav a.active { background:var(--accent); }
nav .badge { background:#fff; color:var(--accent); border-radius:999px; padding:1px 7px; font-size:11px; margin-left:6px; font-weight:700; }
nav .who { margin-left:auto; color:var(--muted); font-size:13px; display:flex; gap:10px; align-items:center; }
main { padding:24px; max-width:1100px; margin:0 auto; }
h2 { margin:0 0 16px; font-size:28px; }
h3 { margin:0 0 12px; font-size:18px; }
table { width:100%; border-collapse:collapse; background:var(--card); border-radius:12px; overflow:hidden; }
th,td { padding:12px; text-align:left; font-size:14px; vertical-align:middle; }
th { background:#0f1218; color:var(--muted); font-weight:600; }
tr + tr td { border-top:1px solid #30303a; }
.chip { padding:4px 10px; border-radius:999px; font-size:12px; font-weight:700; white-space:nowrap; display:inline-block; }
.chip.valid { background:#14532d; color:#bbf7d0; }
.chip.soon { background:#78350f; color:#fde68a; }
.chip.expired { background:#7f1d1d; color:#fecaca; }
form.inline { display:inline; }
button, .btn { background:var(--accent); color:#fff; border:0; padding:10px 16px; border-radius:8px; cursor:pointer; font-size:14px; min-height:44px; display:inline-flex; align-items:center; justify-content:center; text-decoration:none; transition:transform var(--m-press) var(--m-ease), filter var(--m-in) var(--m-ease), background-color var(--m-in) var(--m-ease), border-color var(--m-in) var(--m-ease); }
button.ghost, .btn.ghost { background:transparent; border:1px solid #555b66; color:var(--text); }
button:hover, .btn:hover { transform:translateY(-1px); filter:brightness(1.05); }
button:active, .btn:active { transform:translateY(0) scale(.985); }
button:focus-visible, input:focus-visible, select:focus-visible, a:focus-visible { outline:2px solid #f4b4bf; outline-offset:2px; }
tbody tr:hover td { background:#23232c; }
label { display:block; margin:12px 0 6px; color:#c9cdd4; font-size:13px; font-weight:600; }
input,select { width:100%; padding:10px 12px; border-radius:8px; border:1px solid #3a3f4a; background:#0f1218; color:var(--text); min-height:44px; font-size:15px; transition:border-color 140ms var(--m-ease), box-shadow 140ms var(--m-ease); }
input:focus, select:focus { border-color:var(--accent); box-shadow:0 0 0 3px rgba(155,34,51,.22); }
input::placeholder { color:#7f8691; }
.card { background:var(--card); border-radius:12px; padding:20px; max-width:560px; border:1px solid var(--line); animation:row-in 240ms var(--m-ease-enter) both; }
a.fb, .link { color:#93c5fd; text-decoration:underline; }
.empty { color:var(--muted); padding:24px 0; text-align:center; }
.stats { display:grid; grid-template-columns:repeat(4,1fr); gap:12px; margin-bottom:16px; }
.stat { background:var(--card); border:1px solid var(--line); border-radius:12px; padding:14px 16px; min-width:0; display:block; color:inherit; text-decoration:none; position:relative; transition:transform 180ms var(--m-ease), border-color 180ms var(--m-ease), box-shadow 180ms var(--m-ease); }
.stat:hover { border-color:#555b66; transform:translateY(-2px); }
.stat.active { border-color:var(--accent); box-shadow:0 0 0 1px var(--accent); }
.stat::after { content:""; position:absolute; left:14px; right:14px; bottom:6px; height:2px; border-radius:2px; background:var(--accent); transform:scaleX(0); transform-origin:left center; transition:transform var(--m-slide) var(--m-ease); }
.stat.active::after { transform:scaleX(1); }
.stat b { font-size:24px; display:block; }
.stat span { color:var(--muted); font-size:12px; }
.center { margin:48px auto; }
.banner { padding:12px 14px; border-radius:10px; margin-bottom:16px; border:1px solid #2f6b45; background:#14301f; color:#d1fae5; }
.banner.warn { border-color:#7a4b12; background:#3a2508; color:#fde68a; }
.filterbar { display:flex; gap:10px; align-items:center; flex-wrap:wrap; margin-bottom:16px; }
.filterbar form { display:flex; gap:8px; align-items:center; flex:1; min-width:260px; }
.filterbar input { flex:1; }
.muted { color:var(--muted); }
.small { font-size:13px; }
.actions { display:flex; gap:8px; flex-wrap:wrap; align-items:center; }
.stack { display:flex; flex-direction:column; gap:4px; }
.plan-choices { display:grid; grid-template-columns:repeat(auto-fit,minmax(92px,1fr)); gap:8px; margin-top:6px; }
.plan-choices label { margin:0; border:1px solid #3a3f4a; border-radius:10px; padding:10px; text-align:center; cursor:pointer; background:#0f1218; color:var(--text); min-height:44px; display:flex; align-items:center; justify-content:center; font-weight:600; }
.plan-choices input { position:absolute; opacity:0; width:1px; height:1px; }
.plan-choices label:has(input:checked) { border-color:var(--accent); background:#2a1519; box-shadow:0 0 0 1px var(--accent); }
.plan-choices label:focus-within { outline:2px solid #f4b4bf; outline-offset:2px; }
.plan-custom { margin-top:10px; }
.plan-custom-row { display:flex; gap:8px; }
.plan-custom-row input { flex:1; }
.plan-custom-row select { width:auto; min-width:120px; }
.pending { margin-bottom:16px; }
.section-head { display:flex; justify-content:space-between; align-items:center; gap:12px; margin:20px 0 12px; flex-wrap:wrap; }
.section-head h3 { margin:0; }
.mobile-add { display:none; }
@media (max-width:700px) {
  header { padding:14px 16px; }
  nav { padding:10px 16px; gap:8px; }
  nav .who { width:100%; margin-left:0; justify-content:space-between; }
  main { padding:16px; padding-bottom:92px; }
  .stats { grid-template-columns:repeat(2,1fr); }
  table, tbody, tr, td { display:block; width:100%; }
  thead { display:none; }
  table { background:transparent; }
  tr { background:var(--card); border-radius:12px; margin-bottom:12px; border:1px solid var(--line); overflow:hidden; }
  tr + tr td { border-top:none; }
  td { border:none; padding:8px 12px; display:flex; justify-content:space-between; align-items:flex-start; gap:12px; }
  td::before { content:attr(data-label); color:var(--muted); font-weight:600; font-size:12px; flex:0 0 92px; }
  .actions { width:100%; justify-content:stretch; }
  .actions form.inline, .actions a { flex:1; }
  .actions button, .actions .btn { width:100%; }
  .filterbar form { min-width:0; width:100%; }
  .plan-choices { grid-template-columns:repeat(2,1fr); }
  .mobile-add { display:flex; position:fixed; right:16px; bottom:16px; z-index:20; box-shadow:0 8px 24px rgba(0,0,0,.35); }
}
/* motion layer: enter/exit + confirm dialog, transform/opacity only */
@keyframes row-in { from { opacity:0; transform:translateY(6px); } }
@keyframes banner-in { from { opacity:0; transform:translateY(-4px); } }
tbody tr { animation:row-in 240ms var(--m-ease-enter) both; animation-delay:calc(var(--i,0) * 30ms); }
.banner { animation:banner-in 200ms var(--m-ease-enter) both; }
.modal { border:1px solid var(--line); background:var(--card); color:var(--text); border-radius:12px; padding:20px; width:min(380px, calc(100vw - 32px)); opacity:0; transform:translateY(8px) scale(.98); transition:opacity var(--m-close) var(--m-ease), transform var(--m-close) var(--m-ease), display var(--m-close) allow-discrete; }
.modal:modal { opacity:1; transform:none; }
@starting-style { .modal:modal { opacity:0; transform:translateY(8px) scale(.98); } }
.modal::backdrop { background:rgba(8,8,12,.6); opacity:0; transition:opacity var(--m-close) var(--m-ease); }
.modal:modal::backdrop { opacity:1; }
@starting-style { .modal:modal::backdrop { opacity:0; } }
.modal h3 { margin:0 0 8px; }
.modal p { margin:0; color:var(--muted); }
.modal-actions { display:flex; gap:8px; justify-content:flex-end; margin-top:16px; }
@media (prefers-reduced-motion: no-preference) {
  @view-transition { navigation:auto; }
  ::view-transition-old(root) { animation:160ms ease-out both vt-out; }
  ::view-transition-new(root) { animation:240ms var(--m-ease-enter) both vt-in; }
  @keyframes vt-out { to { opacity:0; transform:translateY(-6px); } }
  @keyframes vt-in { from { opacity:0; transform:translateY(8px); } }
}
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { animation-duration:.01ms !important; animation-delay:0ms !important; transition-duration:.01ms !important; }
}
"#;

pub const JS: &str = r#"
(function () {
  var custom = document.getElementById('plan-custom');
  if (custom) {
    var customRadio = document.getElementById('plan-custom-radio');
    var sync = function (focus) {
      var on = customRadio.checked;
      custom.hidden = !on;
      custom.querySelectorAll('input,select').forEach(function (el) { el.disabled = !on; });
      if (on && focus) { var n = document.getElementById('plan_length'); if (n) n.focus(); }
    };
    document.querySelectorAll('input[name="plan_months"]').forEach(function (r) {
      r.addEventListener('change', function () { sync(true); });
    });
    sync(false);
  }
  var dlg = document.getElementById('confirm-dialog');
  if (!dlg || !dlg.showModal) return;
  var msg = document.getElementById('confirm-msg');
  var ok = document.getElementById('confirm-ok');
  var target = null;
  Array.prototype.forEach.call(document.querySelectorAll('form[data-confirm]'), function (f) {
    f.addEventListener('submit', function (e) {
      if (dlg.open) return;
      e.preventDefault();
      target = f;
      msg.textContent = f.getAttribute('data-confirm');
      ok.textContent = f.getAttribute('data-ok') || 'Confirm';
      dlg.showModal();
    });
  });
  ok.addEventListener('click', function () {
    if (!target) return;
    var f = target;
    target = null;
    f.requestSubmit();
  });
})();
"#;

pub fn page(title: &str, body: Markup, expiring_count: usize, active: &str, user: Option<&str>, is_admin: bool) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                link rel="icon" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 120'%3E%3Ccircle cx='60' cy='60' r='59' fill='%23131818'/%3E%3Ccircle cx='60' cy='60' r='56' fill='none' stroke='%239b2233' stroke-width='1.5'/%3E%3Ccircle cx='60' cy='60' r='43' fill='none' stroke='%239b2233' stroke-width='1.5'/%3E%3Ctext x='60' y='62' text-anchor='middle' dominant-baseline='central' fill='%23fff' font-size='27' font-weight='900' font-family='Arial Black,sans-serif'%3EXGM%3C/text%3E%3C/svg%3E";
                link rel="manifest" href="/manifest.json";
                style { (PreEscaped(CSS)) }
            }
            body {
                header {
                    svg.logo viewBox="0 0 120 120" role="img" aria-label="Xtreme Gym Marikina Heights logo" {
                        circle cx="60" cy="60" r="59" fill="#111827" { }
                        circle cx="60" cy="60" r="56" fill="none" stroke="#9b2233" stroke-width="1.5" { }
                        circle cx="60" cy="60" r="43" fill="none" stroke="#9b2233" stroke-width="1.5" { }
                        defs {
                            path id="xtreme-top" d="M 14,60 A 46,46 0 0 1 106,60" { }
                            path id="xtreme-bottom" d="M 14,60 A 46,46 0 0 0 106,60" { }
                        }
                        text fill="#fff" font-size="10.5" font-weight="700" letter-spacing="1.5" font-family="system-ui, sans-serif" {
                            textPath href="#xtreme-top" startOffset="50%" text-anchor="middle" { "XTREME GYM MARIKINA" }
                            textPath href="#xtreme-bottom" startOffset="50%" text-anchor="middle" { "- EST. 2024 -" }
                        }
                        text x="60" y="62" text-anchor="middle" dominant-baseline="central" fill="#fff" font-size="27" font-weight="900" letter-spacing="1" font-family="'Arial Black', system-ui, sans-serif" { "XGM" }
                    }
                    div {
                        h1 { "Xtreme Gym Marikina Heights" }
                        p.tag { "Membership Tracker" }
                    }
                }
                nav {
                    a href="/" class=(if active == "members" { "active" } else { "" }) { "Members" }
                    a href="/expiring" class=(if active == "expiring" { "active" } else { "" }) {
                        "Expiring Soon"
                        @if expiring_count > 0 { span.badge { (expiring_count) } }
                    }
                    a href="/new" class=(if active == "new" { "active" } else { "" }) { "Add Member" }
                    @if user.is_some() {
                        a href="/account/password" class=(if active == "account" { "active" } else { "" }) { "Password" }
                    }
                    @if is_admin {
                        a href="/account/staff" class=(if active == "staff" { "active" } else { "" }) { "Staff" }
                    }
                    @if let Some(u) = user {
                        div.who {
                            span.small { "Signed in as " strong { (u) } @if is_admin { " (admin)" } }
                            form.inline method="post" action="/logout" { button.ghost { "Logout" } }
                        }
                    }
                }
                main { (body) }
                @if active == "members" {
                    a href="/new" class="btn mobile-add" aria-label="Add member" { "+ Add" }
                }
                dialog.modal id="confirm-dialog" aria-labelledby="confirm-title" {
                    h3 id="confirm-title" { "Confirm" }
                    p id="confirm-msg" { " " }
                    form method="dialog" class="modal-actions" {
                        button.ghost value="cancel" autofocus { "Cancel" }
                        button id="confirm-ok" value="ok" { "Confirm" }
                    }
                }
                script { (PreEscaped(JS)) }
            }
        }
    }
}

pub fn stat_cards(total: usize, valid: usize, soon: usize, expired: usize, active: Option<&str>) -> Markup {
    let a = active.unwrap_or_default();
    let cls = |k:&str| if a==k {"stat active"} else {"stat"};
    html! {
        div.stats {
            a href="/" class=(cls("")) { b { (total) } span { "Total members" } }
            a href="/?status=valid" class=(cls("valid")) { b { (valid) } span { "Valid" } }
            a href="/?status=expiring" class=(cls("expiring")) { b { (soon) } span { "Expiring soon" } }
            a href="/?status=expired" class=(cls("expired")) { b { (expired) } span { "Expired" } }
        }
    }
}

pub fn banner(msg: &str, warn: bool) -> Markup {
    let cls = if warn { "banner warn" } else { "banner" };
    html! { div class=(cls) role="status" { (msg) } }
}

fn chip(status: &Status) -> Markup {
    match status {
        Status::Valid => html! { span.chip.valid { "Valid" } },
        Status::ExpiringSoon => html! { span.chip.soon { "Expiring Soon" } },
        Status::Expired => html! { span.chip.expired { "Expired" } },
    }
}

fn expiry_cell(m: &Member) -> Markup {
    let days = m.days_remaining();
    let label = if days == 0 { "today".to_string() }
        else if days == 1 { "in 1 day".to_string() }
        else if days > 1 { format!("in {days} days") }
        else if days == -1 { "1 day ago".to_string() }
        else { format!("{} days ago", days.abs()) };
    html! { div.stack { span { (m.expiry_date.format("%b %d, %Y")) } span.muted.small { "(" (label) ")" } } }
}

pub fn member_table(list: &[Member], empty_msg: &str) -> Markup {
    if list.is_empty() {
        return html! { div { p.empty { (empty_msg) } @if empty_msg == "No members yet." { p style="text-align:center" { a href="/new" class="btn" { "Add Member" } } } } };
    }
    html! {
        table {
            thead { tr { th { "Name" } th { "Contact" } th { "Facebook" } th { "Start" } th { "Plan" } th { "Expires" } th { "Status" } th { "Actions" } } }
            tbody {
                @for (i, m) in list.iter().enumerate() {
                    tr style=(format!("--i:{}", i.min(11))) {
                        td data-label="Name" { strong { (m.name) } }
                        td data-label="Contact" {
                            @if m.phone.trim().is_empty() { span.muted { "-" } }
                            @else { a.link href=(format!("tel:{}", m.phone.trim())) { (m.phone) } }
                        }
                        td data-label="Facebook" {
                            @if !m.facebook.trim().is_empty() { a.fb href=(normalize_url(&m.facebook)) target="_blank" rel="noopener" { "Open profile" } }
                            @else { span.muted { "-" } }
                        }
                        td data-label="Start" { (m.start_date.format("%b %d, %Y")) }
                        td data-label="Plan" { (m.plan_text()) }
                        td data-label="Expires" { (expiry_cell(m)) }
                        td data-label="Status" { (chip(&m.status())) }
                        td data-label="Actions" {
                            div.actions {
                                a.btn href=(format!("/members/{}/renew", m.id)) { "Renew" }
                                a.btn.ghost href=(format!("/members/{}/edit", m.id)) { "Edit" }
                                form.inline method="post" action=(format!("/members/{}/delete", m.id)) data-confirm=(format!("Delete {}? This can't be undone.", m.name.replace('\'', ""))) data-ok="Delete" {
                                    button.ghost { "Delete" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn search_bar(term: &str, status: &str) -> Markup {
    let status_label = match status { "valid" => "Valid", "expiring" => "Expiring soon", "expired" => "Expired", _ => "" };
    html! {
        div.filterbar {
            form method="get" action="/" {
                input name="q" value=(term) placeholder="Search by name or contact...";
                @if !status.is_empty() { input type="hidden" name="status" value=(status); }
                button type="submit" { "Search" }
            }
            @if !term.is_empty() || !status_label.is_empty() {
                span.small.muted {
                    "Showing: "
                    @if !term.is_empty() { "search \"" (term) "\"" }
                    @if !term.is_empty() && !status_label.is_empty() { ", " }
                    @if !status_label.is_empty() { (status_label) }
                    " "
                    a.link href="/" { "Clear" }
                }
            }
        }
    }
}

pub struct AddFormValues {
    pub name: String,
    pub phone: String,
    pub facebook: String,
    pub start_date: String,
    pub plan: String,
    pub plan_length: String,
    pub plan_unit: String,
}

impl Default for AddFormValues {
    fn default() -> Self {
        Self { name: String::new(), phone: String::new(), facebook: String::new(), start_date: String::new(), plan: "3".to_string(), plan_length: String::new(), plan_unit: "months".to_string() }
    }
}

pub fn add_form(error: Option<&str>, today: &str, v: &AddFormValues) -> Markup {
    let start_date = if v.start_date.is_empty() { today } else { v.start_date.as_str() };
    html! {
        div.card {
            @if let Some(e) = error { p style="color:#fca5a5;margin-top:0" role="alert" { (e) } }
            form method="post" action="/new" {
                label for="name" { "Name" } input id="name" name="name" required maxlength="100" placeholder="Juan Dela Cruz" value=(v.name.as_str());
                label for="phone" { "Contact number" } input id="phone" name="phone" maxlength="30" placeholder="0917 123 4567" value=(v.phone.as_str());
                label for="facebook" { "Facebook link" } input id="facebook" name="facebook" type="text" placeholder="facebook.com/yourpage" value=(v.facebook.as_str());
                label for="start_date" { "Start date" } input id="start_date" name="start_date" type="date" required value=(start_date);
                (plan_picker(&v.plan, &v.plan_length, &v.plan_unit))
                p { button type="submit" { "Add Member" } }
            }
        }
    }
}

fn plan_picker(plan: &str, length: &str, unit: &str) -> Markup {
    html! {
        label { "Plan length" }
        div.plan-choices {
            @for (val, label) in [(1u32, "1 month"), (3, "3 months"), (6, "6 months"), (12, "12 months")] {
                label { input type="radio" name="plan_months" value=(val.to_string()) required checked[plan == val.to_string()]; (label) }
            }
            label { input type="radio" name="plan_months" value="custom" required checked[plan == "custom"] id="plan-custom-radio"; "Custom" }
        }
        div.plan-custom id="plan-custom" hidden[plan != "custom"] {
            label for="plan_length" { "Custom length" }
            div.plan-custom-row {
                input id="plan_length" name="plan_length" type="number" min="1" step="1" inputmode="numeric" placeholder="e.g. 45" value=(length);
                select id="plan_unit" name="plan_unit" aria-label="Plan length unit" {
                    option value="months" selected[unit == "months"] { "Months" }
                    option value="days" selected[unit == "days"] { "Days" }
                }
            }
        }
    }
}

pub fn default_plan_selection(m: &Member) -> (String, String, String) {
    use crate::models::PlanUnit;
    if m.plan_unit == PlanUnit::Months && matches!(m.plan_length, 1 | 3 | 6 | 12) {
        (m.plan_length.to_string(), String::new(), "months".to_string())
    } else {
        ("custom".to_string(), m.plan_length.to_string(), m.plan_unit.as_str().to_string())
    }
}

pub fn renew_form(error: Option<&str>, m: &Member, plan: &str, length: &str, unit: &str) -> Markup {
    html! {
        div.card {
            @if let Some(e) = error { p style="color:#fca5a5;margin-top:0" role="alert" { (e) } }
            p.muted.small { strong { (m.name) } " — currently " (m.plan_text()) ", expires " (m.expiry_date.format("%b %d, %Y")) }
            form method="post" action=(format!("/members/{}/renew", m.id)) {
                (plan_picker(plan, length, unit))
                p.muted.small { "New expiry is calculated from the current expiry date." }
                p { button type="submit" { "Renew membership" } " " a.btn.ghost href="/" { "Cancel" } }
            }
        }
    }
}

pub fn pending_table(list: &[Member]) -> Markup {
    if list.is_empty() {
        return html! {};
    }
    html! {
        section.pending {
            h3 { "Pending approval (" (list.len()) ")" }
            table {
                thead { tr { th { "Name" } th { "Contact" } th { "Start" } th { "Plan" } th { "Submitted by" } th { "Actions" } } }
                tbody {
                    @for (i, m) in list.iter().enumerate() {
                        tr style=(format!("--i:{}", i.min(11))) {
                            td data-label="Name" { strong { (m.name) } }
                            td data-label="Contact" {
                                @if m.phone.trim().is_empty() { span.muted { "-" } }
                                @else { a.link href=(format!("tel:{}", m.phone.trim())) { (m.phone) } }
                            }
                            td data-label="Start" { (m.start_date.format("%b %d, %Y")) }
                            td data-label="Plan" { (m.plan_text()) }
                            td data-label="Submitted by" { (m.requested_by) }
                            td data-label="Actions" {
                                div.actions {
                                    form.inline method="post" action=(format!("/members/{}/approve", m.id)) {
                                        button { "Approve" }
                                    }
                                    form.inline method="post" action=(format!("/members/{}/reject", m.id)) data-confirm=(format!("Reject {}'s membership request?", m.name.replace('\'', ""))) data-ok="Reject" {
                                        button.ghost { "Reject" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn edit_form(m: &Member, error: Option<&str>) -> Markup {
    html! {
        div.card {
            @if let Some(e) = error { p style="color:#fca5a5;margin-top:0" role="alert" { (e) } }
            form method="post" action=(format!("/members/{}/edit", m.id)) {
                label for="name" { "Name" } input id="name" name="name" required maxlength="100" value=(m.name.clone());
                label for="phone" { "Contact number" } input id="phone" name="phone" maxlength="30" value=(m.phone.clone());
                label for="facebook" { "Facebook link" } input id="facebook" name="facebook" type="text" value=(m.facebook.clone());
                p { button { "Save" } " " a.btn.ghost href="/" { "Cancel" } }
            }
        }
    }
}

pub fn login_page(error: bool, msg: Option<&str>) -> Markup {
    html! {
        div.card.center {
            @if error { p style="color:#fca5a5" role="alert" { (msg.unwrap_or("Invalid username or password.")) } }
            form method="post" action="/login" {
                label for="username" { "Username" } input id="username" name="username" required;
                label for="password" { "Password" } input id="password" name="password" type="password" required;
                p { button { "Sign in" } }
            }
        }
    }
}

pub fn password_form(error: Option<&str>) -> Markup {
    html! {
        div.card {
            @if let Some(e) = error { p style="color:#fca5a5;margin-top:0" role="alert" { (e) } }
            form method="post" action="/account/password" {
                label for="current" { "Current password" } input id="current" name="current" type="password" required;
                label for="new_password" { "New password" } input id="new_password" name="new_password" type="password" required minlength="8";
                p.muted.small { "Use at least 8 characters." }
                p { button { "Change password" } }
            }
        }
    }
}

pub fn staff_page(users: &[(String, String)], error: Option<&str>) -> Markup {
    html! {
        div.card style="margin-bottom:16px" {
            @if let Some(e) = error { p style="color:#fca5a5;margin-top:0" role="alert" { (e) } }
            h3 { "Add staff account" }
            form method="post" action="/account/staff" {
                label for="username" { "Username" } input id="username" name="username" required maxlength="50";
                label for="password" { "Password" } input id="password" name="password" type="password" required minlength="8";
                p { button { "Add staff" } }
            }
        }
        div.card {
            h3 { "Accounts" }
            table {
                thead { tr { th { "Username" } th { "Role" } th { "Actions" } } }
                tbody {
                    @for (i, (u, role)) in users.iter().enumerate() {
                        tr style=(format!("--i:{}", i.min(11))) {
                            td data-label="Username" { (u) }
                            td data-label="Role" { (role) }
                            td data-label="Actions" {
                                @if role != "admin" {
                                    form.inline method="post" action=(format!("/account/staff/{}/delete", u)) data-confirm=(format!("Delete account {}?", u)) data-ok="Delete" {
                                        button.ghost { "Delete" }
                                    }
                                } @else { span.muted { "-" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_form_marks_only_chosen_plan() {
        let preset = add_form(None, "2026-12-21", &AddFormValues::default()).into_string();
        assert!(!preset.contains("\"false\""));
        assert!(!preset.contains("checked=\"true\""));
        assert!(preset.contains("id=\"plan-custom\" hidden"));
        assert_eq!(preset.matches(" checked").count(), 1);
        let custom = add_form(
            Some("err"),
            "2026-12-21",
            &AddFormValues { name: "Bad".into(), plan: "custom".into(), plan_length: "400".into(), plan_unit: "days".into(), ..Default::default() },
        ).into_string();
        assert!(!custom.contains("id=\"plan-custom\" hidden"));
        assert!(custom.contains("value=\"400\""));
        assert_eq!(custom.matches(" selected").count(), 1);
        assert!(custom.contains("value=\"days\" selected"));
    }

    #[test]
    fn renew_form_defaults_and_marks_choice() {
        use crate::models::PlanUnit;
        let m = Member {
            id: 7, name: "Live Sample".into(), phone: String::new(), facebook: String::new(),
            start_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
            plan_length: 3, plan_unit: PlanUnit::Months,
            expiry_date: chrono::NaiveDate::from_ymd_opt(2027, 3, 21).unwrap(),
            pending: false, requested_by: String::new(),
        };
        let (plan, len, unit) = default_plan_selection(&m);
        assert_eq!((plan.as_str(), len.as_str(), unit.as_str()), ("3", "", "months"));
        let html = renew_form(None, &m, &plan, &len, &unit).into_string();
        assert!(html.contains("Live Sample"));
        assert!(html.contains("3 months"));
        assert!(html.contains("Mar 21, 2027"));
        assert!(html.contains("action=\"/members/7/renew\""));
        assert!(html.contains("id=\"plan-custom\" hidden"));
        assert_eq!(html.matches(" checked").count(), 1);
        assert!(!html.contains("\"false\"") && !html.contains("checked=\"true\""));
        let day = Member { plan_length: 45, plan_unit: PlanUnit::Days, ..m.clone() };
        let (p, l, u) = default_plan_selection(&day);
        assert_eq!((p.as_str(), l.as_str(), u.as_str()), ("custom", "45", "days"));
        let err = renew_form(Some("1 to 365 days."), &day, "custom", "400", "days").into_string();
        assert!(err.contains("1 to 365 days."));
        assert!(err.contains("value=\"400\""));
        assert!(!err.contains("id=\"plan-custom\" hidden"));
        assert!(err.contains("value=\"days\" selected"));
        assert!(!err.contains("value=\"months\" selected"));
    }
}
