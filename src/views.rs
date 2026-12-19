use crate::models::{Member, Status};
use maud::{html, Markup, PreEscaped, DOCTYPE};

pub const CSS: &str = r#"
:root { --bg:#0f172a; --card:#1e293b; --text:#f8fafc; --muted:#94a3b8; --accent:#ff5a1f; }
* { box-sizing:border-box; }
body { margin:0; font-family:system-ui,Segoe UI,sans-serif; background:var(--bg); color:var(--text); }
header { background:var(--card); padding:16px 24px; border-bottom:3px solid var(--accent); display:flex; align-items:center; gap:16px; }
header .logo { width:64px; height:64px; flex-shrink:0; }
header h1 { margin:0; font-size:22px; letter-spacing:.5px; }
header .tag { margin:4px 0 0; color:var(--muted); font-size:13px; }
nav { padding:12px 24px; display:flex; gap:12px; }
nav a { color:var(--text); text-decoration:none; padding:6px 14px; border-radius:8px; background:var(--card); font-size:14px; }
nav a:hover { background:var(--accent); }
main { padding:24px; max-width:960px; margin:0 auto; }
table { width:100%; border-collapse:collapse; background:var(--card); border-radius:12px; overflow:hidden; }
th,td { padding:10px 12px; text-align:left; font-size:14px; }
th { background:#0b1220; color:var(--muted); font-weight:600; }
tr + tr td { border-top:1px solid #334155; }
.chip { padding:3px 10px; border-radius:999px; font-size:12px; font-weight:600; }
.chip.valid { background:#14532d; color:#86efac; }
.chip.soon { background:#78350f; color:#fcd34d; }
.chip.expired { background:#7f1d1d; color:#fca5a5; }
form.inline { display:inline; }
button { background:var(--accent); color:#fff; border:0; padding:6px 14px; border-radius:8px; cursor:pointer; font-size:13px; }
button.ghost { background:transparent; border:1px solid var(--muted); color:var(--text); }
label { display:block; margin:10px 0 4px; color:var(--muted); font-size:13px; }
input,select { width:100%; padding:8px; border-radius:8px; border:1px solid #334155; background:#0b1220; color:var(--text); }
.card { background:var(--card); border-radius:12px; padding:20px; max-width:480px; }
a.fb { color:#60a5fa; text-decoration:none; }
.empty { color:var(--muted); padding:20px; text-align:center; }
"#;

pub fn page(title: &str, body: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                style { (PreEscaped(CSS)) }
            }
            body {
                header {
                    svg.logo viewBox="0 0 120 120" role="img" aria-label="Xtreme Gym Marikina Heights logo" {
                        circle cx="60" cy="60" r="59" fill="#111827";
                        circle cx="60" cy="60" r="56" fill="none" stroke="#fff" stroke-width="1.5";
                        circle cx="60" cy="60" r="43" fill="none" stroke="#fff" stroke-width="1.5";
                        defs {
                            path id="xtreme-top" d="M 14,60 A 46,46 0 0 1 106,60";
                            path id="xtreme-bottom" d="M 14,60 A 46,46 0 0 0 106,60";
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
                    a href="/" { "Members" }
                    a href="/expiring" { "Expiring Soon" }
                    a href="/new" { "Add Member" }
                    form.inline method="post" action="/logout" style="margin-left:auto" {
                        button.ghost { "Logout" }
                    }
                }
                main { (body) }
            }
        }
    }
}

fn chip(status: &Status) -> Markup {
    match status {
        Status::Valid => html! { span.chip.valid { "Valid" } },
        Status::ExpiringSoon => html! { span.chip.soon { "Expiring Soon" } },
        Status::Expired => html! { span.chip.expired { "Expired" } },
    }
}

pub fn member_table(list: &[Member]) -> Markup {
    if list.is_empty() {
        return html! { p.empty { "No members yet. Add one!" } };
    }
    html! {
        table {
            thead {
                tr {
                    th { "Name" } th { "Contact" } th { "Facebook" }
                    th { "Start" } th { "Plan" } th { "Expires" } th { "Days Left" }
                    th { "Status" } th { "Actions" }
                }
            }
            tbody {
                @for m in list {
                    tr {
                        td { strong { (m.name) } }
                        td { (m.phone) }
                        td {
                            @if !m.facebook.is_empty() {
                                a.fb href=(m.facebook.clone()) target="_blank" { "Link" }
                            } @else { "-" }
                        }
                        td { (m.start_date.format("%b %d, %Y")) }
                        td { (m.plan_months) " mo" }
                        td { (m.expiry_date.format("%b %d, %Y")) }
                        td { (m.days_remaining()) }
                        td { (chip(&m.status())) }
                        td {
                            a href=(format!("/members/{}/edit", m.id)) { button.ghost { "Edit" } }
                            " "
                            form.inline method="post" action=(format!("/members/{}/renew", m.id)) {
                                button { "Renew" }
                            }
                            " "
                            form.inline method="post" action=(format!("/members/{}/delete", m.id)) {
                                button.ghost { "Delete" }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn add_form() -> Markup {
    html! {
        div.card {
            form method="post" action="/new" {
                label { "Name" } input name="name" required placeholder="Juan Dela Cruz";
                label { "Contact number" } input name="phone" placeholder="0917 123 4567";
                label { "Facebook link" } input name="facebook" type="url" placeholder="https://facebook.com/...";
                label { "Start date" } input name="start_date" type="date";
                label { "Plan length" }
                select name="plan_months" {
                    option value="1" { "1 month" }
                    option value="3" { "3 months" }
                    option value="6" { "6 months" }
                    option value="12" { "12 months" }
                }
                p { button { "Add Member" } }
            }
        }
    }
}

pub fn edit_form(m: &Member) -> Markup {
    html! {
        div.card {
            form method="post" action=(format!("/members/{}/edit", m.id)) {
                label { "Name" } input name="name" required value=(m.name.clone());
                label { "Contact number" } input name="phone" value=(m.phone.clone());
                label { "Facebook link" } input name="facebook" type="url" value=(m.facebook.clone());
                p {
                    button { "Save" }
                    " "
                    a href="/" { button.ghost { "Cancel" } }
                }
            }
        }
    }
}

pub fn search_bar(term: &str) -> Markup {
    html! {
        form method="get" action="/" style="margin-bottom:16px" {
            input name="q" value=(term) placeholder="Search by name or contact...";
            " "
            button { "Search" }
        }
    }
}

pub fn login_page(error: bool) -> Markup {
    html! {
        div.card {
            @if error {
                p style="color:#fca5a5" { "Invalid username or password." }
            }
            form method="post" action="/login" {
                label { "Username" } input name="username" required;
                label { "Password" } input name="password" type="password" required;
                p { button { "Sign in" } }
            }
        }
    }
}
