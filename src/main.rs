mod db;
mod models;
mod views;

use axum::{
    extract::{Form, Path, Query, State},
    http::{HeaderMap, HeaderValue},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

type Db = Arc<Mutex<rusqlite::Connection>>;

const COOKIE: &str = "rg_session";

#[derive(Deserialize)]
struct NewMember {
    name: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    facebook: String,
    #[serde(default)]
    start_date: String,
    #[serde(default)]
    plan_months: u32,
}

#[derive(Deserialize)]
struct EditMember {
    name: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    facebook: String,
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

/// Return the logged-in username from the session cookie, if valid.
fn current_user(db: &Db, headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get("cookie")?.to_str().ok()?;
    let token = cookie
        .split(';')
        .find_map(|p| p.trim().strip_prefix(&format!("{COOKIE}=")))?;
    let conn = db.lock().unwrap();
    db::session_user(&conn, token)
}

fn redirect_login() -> Response {
    Redirect::to("/login").into_response()
}

fn expiring_soon(db: &Db) -> usize {
    let conn = db.lock().unwrap();
    db::list(&conn)
        .unwrap_or_default()
        .iter()
        .filter(|m| m.status() == models::Status::ExpiringSoon)
        .count()
}

async fn login_form(State(db): State<Db>) -> Response {
    Html(
        views::page(
            "Sign in",
            views::login_page(false),
            expiring_soon(&db),
            "login",
        )
        .into_string(),
    )
    .into_response()
}

async fn login_post(
    State(db): State<Db>,
    Form(form): Form<LoginRequest>,
) -> Response {
    let soon = expiring_soon(&db);
    let token;
    {
        let conn = db.lock().unwrap();
        if !db::verify_login(&conn, &form.username, &form.password) {
            return Html(
                views::page("Sign in", views::login_page(true), soon, "login")
                    .into_string(),
            )
            .into_response();
        }
        token = format!(
            "t{}{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0),
            db::random_token()
        );
        db::create_session(&conn, &token, &form.username).ok();
    }
    let mut resp = Redirect::to("/").into_response();
    if let Ok(v) = HeaderValue::from_str(&format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax"
    )) {
        resp.headers_mut().insert("set-cookie", v);
    }
    resp
}

async fn index(
    State(db): State<Db>,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let term = q.get("q").cloned().unwrap_or_default().to_lowercase();
    let list = db.lock().unwrap();
    let all = db::list(&list).unwrap_or_default();
    let soon = all
        .iter()
        .filter(|m| m.status() == models::Status::ExpiringSoon)
        .count();
    let valid = all
        .iter()
        .filter(|m| m.status() == models::Status::Valid)
        .count();
    let expired = all
        .iter()
        .filter(|m| m.status() == models::Status::Expired)
        .count();
    let total = all.len();
    let mut members = all;
    if !term.is_empty() {
        members.retain(|m| {
            m.name.to_lowercase().contains(&term) || m.phone.to_lowercase().contains(&term)
        });
    }
    let body = maud::html! {
        div {
            (views::stat_cards(total, valid, soon, expired))
            (views::search_bar(&term))
            (views::member_table(&members))
        }
    };
    Html(views::page("Members", body, soon, "members").into_string()).into_response()
}

async fn expiring(State(db): State<Db>, headers: HeaderMap) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let list = db.lock().unwrap();
    let mut members = db::list(&list).unwrap_or_default();
    members.retain(|m| m.status() == models::Status::ExpiringSoon);
    members.sort_by_key(|m| m.days_remaining());
    Html(
        views::page("Expiring Soon", views::member_table(&members), members.len(), "expiring")
            .into_string(),
    )
    .into_response()
}

async fn new_form(State(db): State<Db>, headers: HeaderMap) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    Html(
        views::page("Add Member", views::add_form(), expiring_soon(&db), "new")
            .into_string(),
    )
    .into_response()
}

async fn logout(State(db): State<Db>, headers: HeaderMap) -> Response {
    if let Some(cookie) = headers.get("cookie").and_then(|c| c.to_str().ok()) {
        if let Some(token) = cookie
            .split(';')
            .find_map(|p| p.trim().strip_prefix(&format!("{COOKIE}=")))
        {
            let conn = db.lock().unwrap();
            conn.execute("DELETE FROM sessions WHERE token = ?1", rusqlite::params![token])
                .ok();
        }
    }
    let mut resp = Redirect::to("/login").into_response();
    let cookie = format!("{COOKIE}=; Path=/; HttpOnly; Max-Age=0");
    resp.headers_mut()
        .insert("set-cookie", HeaderValue::from_str(&cookie).unwrap());
    resp
}

async fn create(
    State(db): State<Db>,
    headers: HeaderMap,
    Form(form): Form<NewMember>,
) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    if form.name.trim().is_empty() {
        return Redirect::to("/new").into_response();
    }
    let start = NaiveDate::parse_from_str(&form.start_date, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());
    let plan = if form.plan_months == 0 { 1 } else { form.plan_months };
    let conn = db.lock().unwrap();
    db::add(&conn, form.name.trim(), form.phone.trim(), form.facebook.trim(), start, plan).ok();
    Redirect::to("/").into_response()
}

async fn edit_form(State(db): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let soon = expiring_soon(&db);
    let conn = db.lock().unwrap();
    match db::get(&conn, id).unwrap_or(None) {
        Some(m) => Html(
            views::page("Edit Member", views::edit_form(&m), soon, "members")
                .into_string(),
        )
        .into_response(),
        None => Html(
            views::page(
                "Edit Member",
                maud::html! { p.empty { "Member not found" } },
                soon,
                "members",
            )
            .into_string(),
        )
        .into_response(),
    }
}

async fn edit_post(
    State(db): State<Db>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<EditMember>,
) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let conn = db.lock().unwrap();
    db::update_contact(&conn, id, form.name.trim(), form.phone.trim(), form.facebook.trim()).ok();
    Redirect::to("/").into_response()
}

async fn renew(State(db): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let conn = db.lock().unwrap();
    db::renew(&conn, id).ok();
    Redirect::to("/").into_response()
}

async fn delete(State(db): State<Db>, headers: HeaderMap, Path(id): Path<i64>) -> Response {
    if current_user(&db, &headers).is_none() {
        return redirect_login();
    }
    let conn = db.lock().unwrap();
    db::delete(&conn, id).ok();
    Redirect::to("/").into_response()
}

pub fn router(db: Db) -> Router {
    Router::new()
        .route("/login", get(login_form).post(login_post))
        .route("/logout", post(logout))
        .route("/", get(index))
        .route("/expiring", get(expiring))
        .route("/new", get(new_form).post(create))
        .route("/members/{id}/edit", get(edit_form).post(edit_post))
        .route("/members/{id}/renew", post(renew))
        .route("/members/{id}/delete", post(delete))
        .with_state(db)
}

#[tokio::main]
async fn main() {
    let path = std::env::var("MEMBERS_DB").unwrap_or_else(|_| {
        // Linux containers (Vercel) have a read-only workdir; /tmp is writable there.
        if cfg!(windows) {
            "members.db".to_string()
        } else {
            "/tmp/members.db".to_string()
        }
    });
    let conn = db::open(&path).expect("open db");
    db::seed_admin(&conn).expect("seed admin");
    let app = router(Arc::new(Mutex::new(conn)));
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap();
    println!("listening on {port}");
    axum::serve(listener, app).await.unwrap();
}
