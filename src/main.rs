use axum::{
    extract::{Form, Path, Query, State},
    http::{HeaderMap, HeaderValue},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use chrono::{Duration, NaiveDate, Utc};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

mod db;
mod models;
mod views;

#[derive(Clone)]
pub struct AppState {
    conn: db::Conn,
    limiter: Arc<Mutex<RateLimiter>>,
}
type Db = AppState;

const COOKIE: &str = "rg_session";

#[derive(Deserialize)]
struct NewMember {
    name: String,
    #[serde(default)] phone: String,
    #[serde(default)] facebook: String,
    #[serde(default)] start_date: String,
    #[serde(default)] plan_months: String,
    #[serde(default)] plan_length: String,
    #[serde(default)] plan_unit: String,
}

fn parse_plan(plan_months: &str, plan_length: &str, plan_unit: &str) -> Result<(u32, models::PlanUnit), &'static str> {
    use models::{validate_plan, PlanUnit};
    if plan_months == "custom" {
        let unit = PlanUnit::parse(plan_unit.trim()).ok_or("Choose months or days for the custom plan.")?;
        let len: u32 = plan_length.trim().parse().map_err(|_| "Enter a whole number for the custom plan length.")?;
        validate_plan(unit, len)?;
        Ok((len, unit))
    } else {
        let len: u32 = plan_months.trim().parse().map_err(|_| "Choose a plan length.")?;
        validate_plan(PlanUnit::Months, len)?;
        Ok((len, PlanUnit::Months))
    }
}
/// Percent-encode a message for the Location query so any UTF-8 name is header-safe.
fn q_msg(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
#[derive(Deserialize)]
struct RenewMember {
    #[serde(default)] plan_months: String,
    #[serde(default)] plan_length: String,
    #[serde(default)] plan_unit: String,
}
#[derive(Deserialize)]
struct EditMember { name: String, #[serde(default)] phone: String, #[serde(default)] facebook: String }
#[derive(Deserialize)]
struct LoginRequest { username: String, password: String }
#[derive(Deserialize)]
struct PasswordForm { current: String, new_password: String }
#[derive(Deserialize)]
struct NewStaff { username: String, password: String }

struct RateLimiter { attempts: std::collections::HashMap<String, (u32, std::time::Instant)> }
impl RateLimiter {
    fn new() -> Self { Self { attempts: std::collections::HashMap::new() } }
    fn check(&mut self, user: &str) -> bool {
        let now = std::time::Instant::now();
        if let Some((n, start)) = self.attempts.get(user).cloned() {
            if now.duration_since(start).as_secs() > 15 * 60 { self.attempts.remove(user); return true; }
            if n >= 5 { return false; }
        }
        true
    }
    fn record_failure(&mut self, user: &str) {
        let now = std::time::Instant::now();
        let entry = self.attempts.entry(user.to_string()).or_insert((0, now));
        if now.duration_since(entry.1).as_secs() > 15 * 60 { *entry = (0, now); }
        entry.0 += 1;
        if self.attempts.len() > 10000 { self.attempts.clear(); }
    }
    fn clear(&mut self, user: &str) { self.attempts.remove(user); }
}

async fn security_headers(req: axum::http::Request<axum::body::Body>, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000"));
    resp
}

async fn current_user(st: &Db, headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get("cookie")?.to_str().ok()?;
    let token = cookie.split(';').find_map(|p| p.trim().strip_prefix(&format!("{COOKIE}=")))?;
    db::session_user(&st.conn, token).await
}
fn redirect_login() -> Response { Redirect::to("/login").into_response() }

fn is_admin_role<'a>(st: &'a Db, user: &'a str) -> impl std::future::Future<Output = bool> + 'a {
    async move { db::user_role(&st.conn, user).await.as_deref() == Some("admin") }
}

async fn expiring_soon(st: &Db) -> usize {
    db::list(&st.conn).await.unwrap_or_default().iter().filter(|m| m.status() == models::Status::ExpiringSoon).count()
}

fn cookie_header(token: &str, max_age: i64) -> HeaderValue {
    let secure = if cfg!(windows) { "" } else { "; Secure" }; // localhost http in dev
    HeaderValue::from_str(&format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax{secure}; Max-Age={max_age}")).unwrap()
}

async fn login_form(State(st): State<Db>, Query(q): Query<std::collections::HashMap<String, String>>) -> Response {
    let soon = expiring_soon(&st).await;
    let msg = q.get("msg").cloned();
    Html(views::page("Sign in", views::login_page(false, msg.as_deref()), soon, "login", None, false).into_string()).into_response()
}

async fn login_post(State(st): State<Db>, Form(form): Form<LoginRequest>) -> Response {
    let soon = expiring_soon(&st).await;
    let user = form.username.trim().to_string();
    if !st.limiter.lock().unwrap().check(&user) {
        return Html(views::page("Sign in", views::login_page(true, Some("Too many attempts. Try again later.")), soon, "login", None, false).into_string()).into_response();
    }
    if !db::verify_login(&st.conn, &user, &form.password).await {
        st.limiter.lock().unwrap().record_failure(&user);
        return Html(views::page("Sign in", views::login_page(true, None), soon, "login", None, false).into_string()).into_response();
    }
    st.limiter.lock().unwrap().clear(&user);
    let token = format!("t{}{}", Utc::now().timestamp_nanos_opt().unwrap_or(0), db::random_token());
    let exp = (Utc::now() + Duration::days(7)).to_rfc3339();
    let _ = db::create_session(&st.conn, &token, &user, &exp).await;
    let mut resp = Redirect::to("/?msg=Signed+in").into_response();
    resp.headers_mut().insert("set-cookie", cookie_header(&token, 7 * 24 * 3600));
    resp
}

async fn logout(State(st): State<Db>, headers: HeaderMap) -> Response {
    if let Some(cookie) = headers.get("cookie").and_then(|c| c.to_str().ok()) {
        if let Some(token) = cookie.split(';').find_map(|p| p.trim().strip_prefix(&format!("{COOKIE}="))) {
            let _ = db::delete_session(&st.conn, token).await;
        }
    }
    let mut resp = Redirect::to("/login").into_response();
    resp.headers_mut().insert("set-cookie", cookie_header("", 0));
    resp
}

async fn index(State(st): State<Db>, headers: HeaderMap, Query(q): Query<std::collections::HashMap<String, String>>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let term_raw = q.get("q").cloned().unwrap_or_default();
    let term = term_raw.to_lowercase();
    let status = q.get("status").cloned().unwrap_or_default();
    let msg = q.get("msg").cloned().unwrap_or_default();
    let all = db::list(&st.conn).await.unwrap_or_default();
    let soon_count = all.iter().filter(|m| m.status() == models::Status::ExpiringSoon).count();
    let valid = all.iter().filter(|m| m.status() == models::Status::Valid).count();
    let expired = all.iter().filter(|m| m.status() == models::Status::Expired).count();
    let total = all.len();
    let mut soon_list: Vec<_> = all.iter().filter(|m| m.status() == models::Status::ExpiringSoon).cloned().collect();
    soon_list.sort_by_key(|m| m.days_remaining());
    soon_list.truncate(5);
    let mut members = all;
    if !term.is_empty() { members.retain(|m| m.name.to_lowercase().contains(&term) || m.phone.to_lowercase().contains(&term)); }
    if !status.is_empty() { members.retain(|m| models::status_matches(m, Some(&status))); }
    let empty_msg = if total == 0 { "No members yet." } else { "No members match this search/filter." };
    let pending_list = if is_admin { db::list_pending(&st.conn).await.unwrap_or_default() } else { Vec::new() };
    let body = maud::html! {
        h2 { "Members" }
        @if !msg.is_empty() { (views::banner(&msg, false)) }
        @if is_admin { (views::pending_table(&pending_list)) }
        (views::stat_cards(total, valid, soon_count, expired, Some(&status)))
        (views::search_bar(&term_raw, &status))
        @if status.is_empty() && term_raw.is_empty() && !soon_list.is_empty() {
            div.section-head { h3 { "Expiring in the next 7 days" } a.link.small href="/expiring" { "View all" } }
            (views::member_table(&soon_list, "No expiring members."))
            div.section-head { h3 { "All members" } span.small.muted { "Sorted by expiry date" } }
        }
        (views::member_table(&members, empty_msg))
    };
    Html(views::page("Members", body, soon_count, "members", Some(&user), is_admin).into_string()).into_response()
}

async fn expiring(State(st): State<Db>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let mut members = db::list(&st.conn).await.unwrap_or_default();
    members.retain(|m| m.status() == models::Status::ExpiringSoon);
    members.sort_by_key(|m| m.days_remaining());
    let n = members.len();
    let body = maud::html! { h2 { "Expiring Soon" } p.muted.small { "Members expiring within 7 days, soonest first." } (views::member_table(&members, "No members expiring soon.")) };
    Html(views::page("Expiring Soon", body, n, "expiring", Some(&user), is_admin).into_string()).into_response()
}

async fn new_form(State(st): State<Db>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
    let body = maud::html! { h2 { "Add Member" } (views::add_form(None, &today, &views::AddFormValues::default())) };
    Html(views::page("Add Member", body, soon, "new", Some(&user), is_admin).into_string()).into_response()
}

async fn create(State(st): State<Db>, headers: HeaderMap, Form(form): Form<NewMember>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
    let plan = parse_plan(&form.plan_months, &form.plan_length, &form.plan_unit);
    let err = models::validate_member(&form.name, &form.phone).err().or_else(|| plan.as_ref().err().copied());
    if let Some(msg) = err {
        let values = views::AddFormValues {
            name: form.name.clone(), phone: form.phone.clone(), facebook: form.facebook.clone(),
            start_date: form.start_date.clone(), plan: form.plan_months.clone(),
            plan_length: form.plan_length.clone(), plan_unit: form.plan_unit.clone(),
        };
        let body = maud::html! { h2 { "Add Member" } (views::add_form(Some(msg), &today, &values)) };
        return Html(views::page("Add Member", body, soon, "new", Some(&user), is_admin).into_string()).into_response();
    }
    let (plan_length, plan_unit) = plan.unwrap_or((3, models::PlanUnit::Months));
    let start = NaiveDate::parse_from_str(&form.start_date, "%Y-%m-%d").unwrap_or_else(|_| Utc::now().date_naive());
    let name = form.name.trim().to_string();
    let pending = !is_admin;
    let _ = db::add(&st.conn, &name, form.phone.trim(), &models::normalize_url(&form.facebook), start, plan_length, plan_unit, pending, &user).await;
    let text = if pending { format!("{name} submitted for admin approval") } else { format!("{name} added") };
    Redirect::to(&format!("/?msg={}", q_msg(&text))).into_response()
}

async fn edit_form(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    match db::get(&st.conn, id).await.unwrap_or(None) {
        Some(m) if m.pending => Redirect::to("/").into_response(),
        Some(m) => {
            let body = maud::html! { h2 { "Edit Member" } (views::edit_form(&m, None)) };
            Html(views::page("Edit Member", body, soon, "members", Some(&user), is_admin).into_string()).into_response()
        }
        None => Html(views::page("Edit Member", maud::html! { p.empty { "Member not found." } a.link href="/" { "Back to members" } }, soon, "members", Some(&user), is_admin).into_string()).into_response(),
    }
}

async fn edit_post(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>, Form(form): Form<EditMember>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    if db::get(&st.conn, id).await.unwrap_or(None).is_some_and(|m| m.pending) {
        return Redirect::to("/").into_response();
    }
    if form.name.trim().is_empty() || form.name.trim().len() > 100 {
        if let Some(m) = db::get(&st.conn, id).await.unwrap_or(None) {
            let body = maud::html! { h2 { "Edit Member" } (views::edit_form(&m, Some("Name is required (max 100 chars)."))) };
            return Html(views::page("Edit Member", body, soon, "members", Some(&user), is_admin).into_string()).into_response();
        }
    }
    let _ = db::update_contact(&st.conn, id, form.name.trim(), form.phone.trim(), &models::normalize_url(&form.facebook)).await;
    Redirect::to("/?msg=Member+updated").into_response()
}

async fn renew_form(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    let m = match db::get(&st.conn, id).await.unwrap_or(None) {
        Some(m) if !m.pending => m,
        _ => return Redirect::to("/").into_response(),
    };
    let (plan, len, unit) = views::default_plan_selection(&m);
    let body = maud::html! { h2 { "Renew Member" } (views::renew_form(None, &m, &plan, &len, &unit)) };
    Html(views::page("Renew Member", body, soon, "members", Some(&user), is_admin).into_string()).into_response()
}

async fn renew(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>, Form(form): Form<RenewMember>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    let m = match db::get(&st.conn, id).await.unwrap_or(None) {
        Some(m) if !m.pending => m,
        _ => return Redirect::to("/").into_response(),
    };
    match parse_plan(&form.plan_months, &form.plan_length, &form.plan_unit) {
        Ok((len, unit)) => {
            if db::renew(&st.conn, id, len, unit).await.unwrap_or(false) {
                Redirect::to("/?msg=Member+renewed").into_response()
            } else {
                Redirect::to("/").into_response()
            }
        }
        Err(msg) => {
            let body = maud::html! { h2 { "Renew Member" } (views::renew_form(Some(msg), &m, &form.plan_months, &form.plan_length, &form.plan_unit)) };
            Html(views::page("Renew Member", body, soon, "members", Some(&user), is_admin).into_string()).into_response()
        }
    }
}
async fn delete(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    if current_user(&st, &headers).await.is_none() { return redirect_login(); }
    if db::get(&st.conn, id).await.unwrap_or(None).is_some_and(|m| m.pending) { return Redirect::to("/").into_response(); }
    let _ = db::delete(&st.conn, id).await;
    Redirect::to("/?msg=Member+deleted").into_response()
}
async fn approve(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    if !is_admin_role(&st, &user).await { return Redirect::to("/").into_response(); }
    let changed = db::approve(&st.conn, id).await.unwrap_or(false);
    Redirect::to(if changed { "/?msg=Member+approved" } else { "/?msg=Nothing+to+approve" }).into_response()
}
async fn reject(State(st): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    if !is_admin_role(&st, &user).await { return Redirect::to("/").into_response(); }
    let changed = db::reject(&st.conn, id).await.unwrap_or(false);
    Redirect::to(if changed { "/?msg=Request+rejected" } else { "/?msg=Nothing+to+reject" }).into_response()
}

async fn password_form(State(st): State<Db>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    let body = maud::html! { h2 { "Change Password" } (views::password_form(None)) };
    Html(views::page("Change Password", body, soon, "account", Some(&user), is_admin).into_string()).into_response()
}
async fn password_post(State(st): State<Db>, headers: HeaderMap, Form(form): Form<PasswordForm>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    let is_admin = is_admin_role(&st, &user).await;
    let soon = expiring_soon(&st).await;
    if form.new_password.len() < 8 {
        let body = maud::html! { h2 { "Change Password" } (views::password_form(Some("New password must be at least 8 characters."))) };
        return Html(views::page("Change Password", body, soon, "account", Some(&user), is_admin).into_string()).into_response();
    }
    match db::change_password(&st.conn, &user, &form.current, &form.new_password).await {
        Ok(true) => Redirect::to("/login?msg=Password+updated.+Sign+in+again.").into_response(),
        _ => {
            let body = maud::html! { h2 { "Change Password" } (views::password_form(Some("Current password is incorrect."))) };
            Html(views::page("Change Password", body, soon, "account", Some(&user), is_admin).into_string()).into_response()
        }
    }
}

async fn staff_page(State(st): State<Db>, headers: HeaderMap, Query(q): Query<std::collections::HashMap<String, String>>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    if !is_admin_role(&st, &user).await { return Redirect::to("/").into_response(); }
    let soon = expiring_soon(&st).await;
    let users = db::list_users(&st.conn).await.unwrap_or_default();
    let msg = q.get("msg").cloned().unwrap_or_default();
    let body = maud::html! { h2 { "Staff Accounts" } p.muted.small { "Manage who can sign in. Staff can manage members but not accounts." } @if !msg.is_empty() { (views::banner(&msg,false)) } (views::staff_page(&users, None)) };
    Html(views::page("Staff Accounts", body, soon, "staff", Some(&user), true).into_string()).into_response()
}
async fn staff_post(State(st): State<Db>, headers: HeaderMap, Form(form): Form<NewStaff>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    if !is_admin_role(&st, &user).await { return Redirect::to("/").into_response(); }
    let soon = expiring_soon(&st).await;
    let username = form.username.trim();
    let err = if username.is_empty() || username.len() > 50 { Some("Username required (max 50 chars).") }
    else if form.password.len() < 8 { Some("Password must be at least 8 characters.") }
    else { None };
    if let Some(e) = err {
        let users = db::list_users(&st.conn).await.unwrap_or_default();
        let body = maud::html! { h2 { "Staff Accounts" } p.muted.small { "Manage who can sign in. Staff can manage members but not accounts." } (views::staff_page(&users, Some(e))) };
        return Html(views::page("Staff Accounts", body, soon, "staff", Some(&user), true).into_string()).into_response();
    }
    let ok = db::create_staff(&st.conn, username, &form.password).await.unwrap_or(false);
    if !ok {
        let users = db::list_users(&st.conn).await.unwrap_or_default();
        let body = maud::html! { h2 { "Staff Accounts" } p.muted.small { "Manage who can sign in. Staff can manage members but not accounts." } (views::staff_page(&users, Some("Username already exists."))) };
        return Html(views::page("Staff Accounts", body, soon, "staff", Some(&user), true).into_string()).into_response();
    }
    Redirect::to("/account/staff?msg=Staff+account+added").into_response()
}
async fn staff_delete(State(st): State<Db>, headers: HeaderMap, Path(username): Path<String>) -> Response {
    let Some(user) = current_user(&st, &headers).await else { return redirect_login(); };
    if !is_admin_role(&st, &user).await { return Redirect::to("/").into_response(); }
    let _ = db::delete_user(&st.conn, &username).await;
    Redirect::to("/account/staff?msg=Account+deleted").into_response()
}

async fn manifest() -> Response {
    let json = serde_json_stub();
    ([("content-type", "application/manifest+json")], json).into_response()
}
fn serde_json_stub() -> String {
    r##"{"name":"Xtreme Gym Tracker","short_name":"XGM","display":"standalone","background_color":"#131318","theme_color":"#9b2233","icons":[{"src":"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 120'%3E%3Ccircle cx='60' cy='60' r='59' fill='%23111827'/%3E%3Ccircle cx='60' cy='60' r='56' fill='none' stroke='%239b2233' stroke-width='1.5'/%3E%3Ccircle cx='60' cy='60' r='43' fill='none' stroke='%239b2233' stroke-width='1.5'/%3E%3Ctext x='60' y='62' text-anchor='middle' dominant-baseline='central' fill='%23fff' font-size='27' font-weight='900' font-family='Arial Black,sans-serif'%3EXGM%3C/text%3E%3C/svg%3E","sizes":"any","type":"image/svg+xml"}]}"##.to_string()
}

async fn cron_digest(State(st): State<Db>, headers: HeaderMap) -> Response {
    let secret = std::env::var("CRON_SECRET").unwrap_or_default();
    if secret.is_empty() { return (axum::http::StatusCode::OK, "CRON_SECRET not set").into_response(); }
    let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("");
    if auth != format!("Bearer {secret}") { return (axum::http::StatusCode::UNAUTHORIZED, "unauthorized").into_response(); }
    let list = db::list(&st.conn).await.unwrap_or_default();
    let mut expiring: Vec<_> = list.into_iter().filter(|m| m.status() == models::Status::ExpiringSoon).collect();
    expiring.sort_by_key(|m| m.days_remaining());
    if expiring.is_empty() { return (axum::http::StatusCode::OK, "empty digest").into_response(); }
    let mut body = String::from("Xtreme Gym Marikina Heights - members expiring soon:\n\n");
    for m in &expiring { body.push_str(&format!("- {} (expires {}, {} days left)\n", m.name, m.expiry_date.format("%b %d %Y"), m.days_remaining())); }
    let key = std::env::var("RESEND_API_KEY").unwrap_or_default();
    let to = std::env::var("DIGEST_EMAIL").unwrap_or_default();
    if key.is_empty() || to.is_empty() { eprintln!("digest (no email configured):\n{body}"); return (axum::http::StatusCode::OK, "logged").into_response(); }
    let payload = format!("{{\"from\":\"Xtreme Gym <onboarding@resend.dev>\",\"to\":[\"{}\"],\"subject\":\"Expiring memberships\",\"text\":{}}}", to.replace('"',""), json_string(&body));
    let res = ureq::post("https://api.resend.com/emails").set("Authorization", &format!("Bearer {key}")).set("Content-Type", "application/json").send_string(&payload);
    match res { Ok(_) => (axum::http::StatusCode::OK, "sent").into_response(), Err(e) => { eprintln!("digest send failed: {e}"); (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "send failed").into_response() } }
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() { match c { '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"), '\n' => out.push_str("\\n"), '\r' => {}, c => out.push(c) } }
    out.push('"'); out
}

pub fn router(st: Db) -> Router {
    Router::new()
        .route("/login", get(login_form).post(login_post))
        .route("/logout", post(logout))
        .route("/", get(index))
        .route("/expiring", get(expiring))
        .route("/new", get(new_form).post(create))
        .route("/members/{id}/edit", get(edit_form).post(edit_post))
        .route("/members/{id}/renew", get(renew_form).post(renew))
        .route("/members/{id}/delete", post(delete))
        .route("/members/{id}/approve", post(approve))
        .route("/members/{id}/reject", post(reject))
        .route("/account/password", get(password_form).post(password_post))
        .route("/account/staff", get(staff_page).post(staff_post))
        .route("/account/staff/{username}/delete", post(staff_delete))
        .route("/manifest.json", get(manifest))
        .route("/cron/digest", get(cron_digest))
        .layer(middleware::from_fn(security_headers))
        .with_state(st)
}

#[tokio::main]
async fn main() {
    let db_url = std::env::var("TURSO_DATABASE_URL")
        .or_else(|_| std::env::var("MEMBERS_DB"))
        .unwrap_or_else(|_| if cfg!(windows) { "members.db".to_string() } else { "/tmp/members.db".to_string() });
    let token = std::env::var("TURSO_AUTH_TOKEN").ok();
    let conn = db::open(&db_url, token.as_deref()).await.expect("open db");
    db::seed_admin(&conn).await.expect("seed admin");
    let app = router(AppState { conn, limiter: Arc::new(Mutex::new(RateLimiter::new())) });
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap();
    println!("listening on {port}");
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msg_encoding_is_url_safe() {
        assert_eq!(q_msg("Juan Dela Cruz added"), "Juan+Dela+Cruz+added");
        assert_eq!(q_msg("José & Co"), "Jos%C3%A9+%26+Co");
        assert_eq!(q_msg("a/b?c#d"), "a%2Fb%3Fc%23d");
    }

    #[test]
    fn preset_plan_parses() {
        assert_eq!(parse_plan("6", "", ""), Ok((6, models::PlanUnit::Months)));
        assert_eq!(parse_plan("1", "", ""), Ok((1, models::PlanUnit::Months)));
    }

    #[test]
    fn custom_plan_parses() {
        assert_eq!(parse_plan("custom", "45", "days"), Ok((45, models::PlanUnit::Days)));
        assert_eq!(parse_plan("custom", "18", "months"), Ok((18, models::PlanUnit::Months)));
    }

    #[test]
    fn custom_plan_rejects_bad_input() {
        for (l, u) in [("0", "days"), ("400", "days"), ("abc", "months"), ("5", "weeks"), ("5", "")] {
            assert!(parse_plan("custom", l, u).is_err(), "{l} {u}");
        }
        assert!(parse_plan("", "", "").is_err());
        assert!(parse_plan("custom", "61", "months").is_err());
    }
}
