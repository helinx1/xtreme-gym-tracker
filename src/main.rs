mod db;
mod models;
mod views;

use axum::{
    extract::{Form, Path, Query, State},
    response::{Html, Redirect},
    routing::{get, post},
    Router,
};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

type Db = Arc<Mutex<rusqlite::Connection>>;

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

async fn index(
    State(db): State<Db>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Html<String> {
    let term = q.get("q").cloned().unwrap_or_default().to_lowercase();
    let list = db.lock().unwrap();
    let mut members = db::list(&list).unwrap_or_default();
    if !term.is_empty() {
        members.retain(|m| {
            m.name.to_lowercase().contains(&term) || m.phone.to_lowercase().contains(&term)
        });
    }
    let body = maud::html! {
        div {
            (views::search_bar(&term))
            (views::member_table(&members))
        }
    };
    Html(views::page("Members", body).into_string())
}

async fn edit_form(State(db): State<Db>, Path(id): Path<i64>) -> Html<String> {
    let conn = db.lock().unwrap();
    match db::get(&conn, id).unwrap_or(None) {
        Some(m) => Html(views::page("Edit Member", views::edit_form(&m)).into_string()),
        None => Html(views::page("Edit Member", maud::html! { p.empty { "Member not found" } }).into_string()),
    }
}

async fn edit_post(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Form(form): Form<EditMember>,
) -> Redirect {
    let conn = db.lock().unwrap();
    db::update_contact(
        &conn,
        id,
        form.name.trim(),
        form.phone.trim(),
        form.facebook.trim(),
    )
    .ok();
    Redirect::to("/")
}

async fn expiring(State(db): State<Db>) -> Html<String> {
    let list = db.lock().unwrap();
    let mut members = db::list(&list).unwrap_or_default();
    members.retain(|m| m.status() == models::Status::ExpiringSoon);
    members.sort_by_key(|m| m.days_remaining());
    Html(
        views::page("Expiring Soon", views::member_table(&members))
            .into_string(),
    )
}

async fn new_form() -> Html<String> {
    Html(views::page("Add Member", views::add_form()).into_string())
}

async fn create(State(db): State<Db>, Form(form): Form<NewMember>) -> Redirect {
    if form.name.trim().is_empty() {
        return Redirect::to("/new");
    }
    let start = NaiveDate::parse_from_str(&form.start_date, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());
    let plan = if form.plan_months == 0 { 1 } else { form.plan_months };
    let conn = db.lock().unwrap();
    db::add(
        &conn,
        form.name.trim(),
        form.phone.trim(),
        form.facebook.trim(),
        start,
        plan,
    )
    .ok();
    Redirect::to("/")
}

async fn renew(State(db): State<Db>, Path(id): Path<i64>) -> Redirect {
    let conn = db.lock().unwrap();
    db::renew(&conn, id).ok();
    Redirect::to("/")
}

async fn delete(State(db): State<Db>, Path(id): Path<i64>) -> Redirect {
    let conn = db.lock().unwrap();
    db::delete(&conn, id).ok();
    Redirect::to("/")
}

pub fn router(db: Db) -> Router {
    Router::new()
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
    let path = std::env::var("MEMBERS_DB").unwrap_or_else(|_| "members.db".to_string());
    let conn = db::open(&path).expect("open db");
    let app = router(Arc::new(Mutex::new(conn)));
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap();
    println!("listening on {port}");
    axum::serve(listener, app).await.unwrap();
}
