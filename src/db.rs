use crate::models::{expiry, Member, PlanUnit};
use chrono::NaiveDate;
use sha2::{Digest, Sha256};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS members (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    facebook TEXT NOT NULL DEFAULT '',
    start_date TEXT NOT NULL,
    plan_months INTEGER NOT NULL,
    expiry_date TEXT NOT NULL,
    plan_unit TEXT NOT NULL DEFAULT 'months',
    pending INTEGER NOT NULL DEFAULT 0,
    requested_by TEXT NOT NULL DEFAULT ''
);";
pub const USERS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    salt TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'staff'
);";
pub const SESSIONS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sessions (
    token TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    expires_at TEXT NOT NULL
);";

fn hash(salt: &str, password: &str) -> String {
    Sha256::digest(format!("{salt}{password}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn random_token() -> String { random_hex(16) }
fn random_hex(n: usize) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    (0..n).map(|_| { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); format!("{:x}", x as u8) }).collect()
}

pub type DbError = libsql::Error;
pub type Conn = libsql::Connection;

pub async fn open(path_or_url: &str, token: Option<&str>) -> Result<Conn, DbError> {
    let db = if path_or_url.starts_with("libsql://") || path_or_url.starts_with("https://") {
        libsql::Builder::new_remote(path_or_url.to_string(), token.unwrap_or_default().to_string()).build().await?
    } else {
        libsql::Builder::new_local(path_or_url).build().await?
    };
    let conn = db.connect()?;
    conn.execute(SCHEMA, ()).await?;
    conn.execute(USERS_SCHEMA, ()).await?;
    conn.execute(SESSIONS_SCHEMA, ()).await?;
    migrate(&conn).await;
    Ok(conn)
}

async fn migrate(conn: &Conn) {
    // migrations for existing DBs
    let _ = conn.execute("ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'staff'", ()).await;
    let _ = conn.execute("ALTER TABLE sessions ADD COLUMN expires_at TEXT NOT NULL DEFAULT ''", ()).await;
    let _ = conn.execute("ALTER TABLE members ADD COLUMN plan_unit TEXT NOT NULL DEFAULT 'months'", ()).await;
    let _ = conn.execute("ALTER TABLE members ADD COLUMN pending INTEGER NOT NULL DEFAULT 0", ()).await;
    let _ = conn.execute("ALTER TABLE members ADD COLUMN requested_by TEXT NOT NULL DEFAULT ''", ()).await;
}

pub async fn seed_admin(conn: &Conn) -> Result<(), DbError> {
    let mut rows = conn.query("SELECT COUNT(*) FROM users", ()).await?;
    let count: i64 = rows.next().await?.map(|r| r.get(0).unwrap_or(0)).unwrap_or(0);
    if count > 0 {
        // ensure existing admin has role admin
        let _ = conn.execute("UPDATE users SET role='admin' WHERE username='admin'", ()).await;
        return Ok(());
    }
    let salt = random_hex(8);
    let hashed = hash(&salt, "admin123");
    conn.execute("INSERT INTO users (username, salt, password_hash, role) VALUES ('admin', ?1, ?2, 'admin')", libsql::params![salt, hashed]).await?;
    Ok(())
}

pub async fn verify_login(conn: &Conn, username: &str, password: &str) -> bool {
    let mut rows = match conn.query("SELECT salt, password_hash FROM users WHERE username = ?1", libsql::params![username]).await { Ok(r)=>r, Err(_)=>return false };
    let row = match rows.next().await { Ok(Some(r))=>r, _=>return false };
    let salt: String = row.get(0).unwrap_or_default();
    let h: String = row.get(1).unwrap_or_default();
    hash(&salt, password) == h
}

pub async fn create_session(conn: &Conn, token: &str, username: &str, expires_at: &str) -> Result<(), DbError> {
    conn.execute("DELETE FROM sessions WHERE expires_at != '' AND expires_at < ?1", libsql::params![chrono::Utc::now().to_rfc3339()]).await.ok();
    conn.execute("INSERT INTO sessions (token, username, expires_at) VALUES (?1, ?2, ?3)", libsql::params![token, username, expires_at]).await?;
    Ok(())
}

pub async fn session_user(conn: &Conn, token: &str) -> Option<String> {
    let mut rows = conn.query("SELECT username, expires_at FROM sessions WHERE token = ?1", libsql::params![token]).await.ok()?;
    let row = rows.next().await.ok()??;
    let user: String = row.get(0).ok()?;
    let exp: String = row.get(1).unwrap_or_default();
    if !exp.is_empty() {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&exp) {
            if dt < chrono::Utc::now() { let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", libsql::params![token]).await; return None; }
        }
    }
    Some(user)
}

pub async fn delete_session(conn: &Conn, token: &str) -> Result<(), DbError> {
    conn.execute("DELETE FROM sessions WHERE token = ?1", libsql::params![token]).await?;
    Ok(())
}

pub async fn change_password(conn: &Conn, username: &str, current: &str, new: &str) -> Result<bool, DbError> {
    if !verify_login(conn, username, current).await { return Ok(false); }
    let salt = random_hex(8);
    let hashed = hash(&salt, new);
    conn.execute("UPDATE users SET salt=?1, password_hash=?2 WHERE username=?3", libsql::params![salt, hashed, username]).await?;
    conn.execute("DELETE FROM sessions WHERE username=?1", libsql::params![username]).await?;
    Ok(true)
}

pub async fn user_role(conn: &Conn, username: &str) -> Option<String> {
    let mut rows = conn.query("SELECT role FROM users WHERE username = ?1", libsql::params![username]).await.ok()?;
    let row = rows.next().await.ok()??;
    row.get(0).ok()
}

pub async fn list_users(conn: &Conn) -> Result<Vec<(String, String)>, DbError> {
    let mut rows = conn.query("SELECT username, role FROM users ORDER BY id ASC", ()).await?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await? { out.push((row.get(0)?, row.get(1)?)); }
    Ok(out)
}

pub async fn create_staff(conn: &Conn, username: &str, password: &str) -> Result<bool, DbError> {
    let salt = random_hex(8);
    let hashed = hash(&salt, password);
    match conn.execute("INSERT INTO users (username, salt, password_hash, role) VALUES (?1, ?2, ?3, 'staff')", libsql::params![username, salt, hashed]).await {
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

pub async fn delete_user(conn: &Conn, username: &str) -> Result<bool, DbError> {
    let mut rows = conn.query("SELECT role FROM users WHERE username=?1", libsql::params![username]).await?;
    let role: String = match rows.next().await? { Some(r) => r.get(0)?, None => return Ok(false) };
    if role == "admin" {
        let mut c = conn.query("SELECT COUNT(*) FROM users WHERE role='admin'", ()).await?;
        let n: i64 = c.next().await?.map(|r| r.get(0).unwrap_or(0)).unwrap_or(0);
        if n <= 1 { return Ok(false); }
    }
    conn.execute("DELETE FROM users WHERE username=?1", libsql::params![username]).await?;
    conn.execute("DELETE FROM sessions WHERE username=?1", libsql::params![username]).await?;
    Ok(true)
}

const MEMBER_COLS: &str = "id, name, phone, facebook, start_date, plan_months, plan_unit, expiry_date, pending, requested_by";

fn member_from_row(row: &libsql::Row) -> Result<Member, DbError> {
    Ok(Member {
        id: row.get(0)?,
        name: row.get(1)?,
        phone: row.get(2)?,
        facebook: row.get(3)?,
        start_date: NaiveDate::parse_from_str(&row.get::<String>(4)?, "%Y-%m-%d").unwrap_or_default(),
        plan_length: row.get::<i64>(5)? as u32,
        plan_unit: PlanUnit::parse(&row.get::<String>(6)?).unwrap_or(PlanUnit::Months),
        expiry_date: NaiveDate::parse_from_str(&row.get::<String>(7)?, "%Y-%m-%d").unwrap_or_default(),
        pending: row.get::<i64>(8)? != 0,
        requested_by: row.get(9)?,
    })
}

pub async fn add(conn: &Conn, name: &str, phone: &str, facebook: &str, start: NaiveDate, plan_length: u32, plan_unit: PlanUnit, pending: bool, requested_by: &str) -> Result<i64, DbError> {
    let exp = expiry(start, plan_length, plan_unit);
    conn.execute(
        "INSERT INTO members (name, phone, facebook, start_date, plan_months, expiry_date, plan_unit, pending, requested_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        libsql::params![name, phone, facebook, start.format("%Y-%m-%d").to_string(), plan_length as i64, exp.format("%Y-%m-%d").to_string(), plan_unit.as_str(), pending as i64, requested_by],
    ).await?;
    Ok(conn.last_insert_rowid())
}

async fn query_members(conn: &Conn, sql: &str) -> Result<Vec<Member>, DbError> {
    let mut rows = conn.query(sql, ()).await?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await? {
        out.push(member_from_row(&row)?);
    }
    Ok(out)
}

/// Approved members only — the single display gate for stats, search, expiring and digest.
pub async fn list(conn: &Conn) -> Result<Vec<Member>, DbError> {
    query_members(conn, &format!("SELECT {MEMBER_COLS} FROM members WHERE pending = 0 ORDER BY expiry_date ASC")).await
}

pub async fn list_pending(conn: &Conn) -> Result<Vec<Member>, DbError> {
    query_members(conn, &format!("SELECT {MEMBER_COLS} FROM members WHERE pending = 1 ORDER BY id ASC")).await
}

pub async fn get(conn: &Conn, id: i64) -> Result<Option<Member>, DbError> {
    let mut rows = conn.query(&format!("SELECT {MEMBER_COLS} FROM members WHERE id = ?1"), libsql::params![id]).await?;
    if let Some(row) = rows.next().await? {
        return Ok(Some(member_from_row(&row)?));
    }
    Ok(None)
}

pub async fn update_contact(conn: &Conn, id: i64, name: &str, phone: &str, facebook: &str) -> Result<(), DbError> {
    conn.execute("UPDATE members SET name = ?1, phone = ?2, facebook = ?3 WHERE id = ?4 AND pending = 0", libsql::params![name, phone, facebook, id]).await?;
    Ok(())
}
pub async fn renew(conn: &Conn, id: i64, length: u32, unit: PlanUnit) -> Result<bool, DbError> {
    let Some(m) = get(conn, id).await? else { return Ok(false); };
    if m.pending { return Ok(false); }
    let new_exp = expiry(m.expiry_date, length, unit);
    let n = conn.execute(
        "UPDATE members SET expiry_date = ?1, plan_months = ?2, plan_unit = ?3 WHERE id = ?4 AND pending = 0",
        libsql::params![new_exp.format("%Y-%m-%d").to_string(), length as i64, unit.as_str(), id],
    ).await?;
    Ok(n > 0)
}
pub async fn delete(conn: &Conn, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM members WHERE id = ?1 AND pending = 0", libsql::params![id]).await?;
    Ok(())
}
pub async fn approve(conn: &Conn, id: i64) -> Result<bool, DbError> {
    let n = conn.execute("UPDATE members SET pending = 0 WHERE id = ?1 AND pending = 1", libsql::params![id]).await?;
    Ok(n > 0)
}
pub async fn reject(conn: &Conn, id: i64) -> Result<bool, DbError> {
    let n = conn.execute("DELETE FROM members WHERE id = ?1 AND pending = 1", libsql::params![id]).await?;
    Ok(n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn add_and_list() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        add(&conn, "Juan", "0917", "fb.com/juan", start, 3, PlanUnit::Months, false, "").await.unwrap();
        let list = list(&conn).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Juan");
        assert_eq!(list[0].expiry_date, NaiveDate::from_ymd_opt(2026, 4, 1).unwrap());
        assert_eq!(list[0].plan_text(), "3 months");
    }
    #[tokio::test]
    async fn renew_extends() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Ana", "", "", start, 1, PlanUnit::Months, false, "").await.unwrap();
        assert!(renew(&conn, id, 1, PlanUnit::Months).await.unwrap());
        let m = list(&conn).await.unwrap().remove(0);
        assert_eq!(m.expiry_date, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
    }
    #[tokio::test]
    async fn renew_changes_plan() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Eli", "", "", start, 3, PlanUnit::Months, false, "").await.unwrap();
        assert!(renew(&conn, id, 45, PlanUnit::Days).await.unwrap());
        let m = list(&conn).await.unwrap().remove(0);
        assert_eq!(m.expiry_date, NaiveDate::from_ymd_opt(2026, 5, 16).unwrap());
        assert_eq!(m.plan_text(), "45 days");
        assert_eq!(m.plan_unit, PlanUnit::Days);
        assert_eq!(m.plan_length, 45);
    }
    #[tokio::test]
    async fn renew_clamps_month_end_like_expiry() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2025, 12, 31).unwrap();
        let id = add(&conn, "Cal", "", "", start, 1, PlanUnit::Months, false, "").await.unwrap();
        assert_eq!(list(&conn).await.unwrap()[0].expiry_date, NaiveDate::from_ymd_opt(2026, 1, 31).unwrap());
        assert!(renew(&conn, id, 1, PlanUnit::Months).await.unwrap());
        assert_eq!(list(&conn).await.unwrap()[0].expiry_date, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }
    #[tokio::test]
    async fn renew_false_for_pending_and_missing() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Pax", "", "", start, 1, PlanUnit::Months, true, "s").await.unwrap();
        assert!(!renew(&conn, id, 12, PlanUnit::Months).await.unwrap());
        let p = list_pending(&conn).await.unwrap();
        assert_eq!(p[0].expiry_date, NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
        assert_eq!(p[0].plan_text(), "1 month");
        assert!(!renew(&conn, 99999, 1, PlanUnit::Months).await.unwrap());
    }
    #[tokio::test]
    async fn pending_hidden_until_approved() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Bea", "", "", start, 1, PlanUnit::Months, true, "staff1").await.unwrap();
        assert!(list(&conn).await.unwrap().is_empty());
        let p = list_pending(&conn).await.unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].requested_by, "staff1");
        assert!(p[0].pending);
        assert!(approve(&conn, id).await.unwrap());
        assert!(list_pending(&conn).await.unwrap().is_empty());
        let live = list(&conn).await.unwrap();
        assert_eq!(live.len(), 1);
        assert!(!live[0].pending);
        assert!(!approve(&conn, id).await.unwrap());
    }
    #[tokio::test]
    async fn reject_only_pending() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let pending_id = add(&conn, "Pia", "", "", start, 1, PlanUnit::Months, true, "s").await.unwrap();
        let live_id = add(&conn, "Lia", "", "", start, 1, PlanUnit::Months, false, "").await.unwrap();
        assert!(reject(&conn, pending_id).await.unwrap());
        assert!(list_pending(&conn).await.unwrap().is_empty());
        assert!(!reject(&conn, live_id).await.unwrap());
        assert_eq!(list(&conn).await.unwrap().len(), 1);
        assert!(get(&conn, pending_id).await.unwrap().is_none());
    }
    #[tokio::test]
    async fn day_plan_renews_in_days() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Day", "", "", start, 45, PlanUnit::Days, false, "").await.unwrap();
        let m = list(&conn).await.unwrap().remove(0);
        assert_eq!(m.expiry_date, NaiveDate::from_ymd_opt(2026, 2, 15).unwrap());
        assert_eq!(m.plan_text(), "45 days");
        renew(&conn, id, 45, PlanUnit::Days).await.unwrap();
        assert_eq!(list(&conn).await.unwrap().remove(0).expiry_date, NaiveDate::from_ymd_opt(2026, 4, 1).unwrap());
    }
    #[tokio::test]
    async fn pending_cannot_be_edited_renewed_or_deleted() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Pen", "", "", start, 1, PlanUnit::Months, true, "s").await.unwrap();
        update_contact(&conn, id, "Hacked", "", "").await.unwrap();
        assert!(!renew(&conn, id, 1, PlanUnit::Months).await.unwrap());
        delete(&conn, id).await.unwrap();
        let p = list_pending(&conn).await.unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].name, "Pen");
        assert_eq!(p[0].expiry_date, NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
    }
    #[tokio::test]
    async fn legacy_members_table_migrates() {
        let conn = open(":memory:", None).await.unwrap();
        conn.execute("DROP TABLE members", ()).await.unwrap();
        conn.execute("CREATE TABLE members (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, phone TEXT NOT NULL DEFAULT '', facebook TEXT NOT NULL DEFAULT '', start_date TEXT NOT NULL, plan_months INTEGER NOT NULL, expiry_date TEXT NOT NULL)", ()).await.unwrap();
        conn.execute("INSERT INTO members (name, start_date, plan_months, expiry_date) VALUES ('Old', '2026-01-01', 3, '2026-04-01')", ()).await.unwrap();
        migrate(&conn).await;
        let list = list(&conn).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Old");
        assert!(!list[0].pending);
        assert_eq!(list[0].plan_unit, PlanUnit::Months);
        assert_eq!(list[0].plan_length, 3);
    }
    #[tokio::test]
    async fn admin_login() {
        let conn = open(":memory:", None).await.unwrap();
        seed_admin(&conn).await.unwrap();
        assert!(verify_login(&conn, "admin", "admin123").await);
        assert!(!verify_login(&conn, "admin", "wrong").await);
        assert!(!verify_login(&conn, "nobody", "admin123").await);
        create_session(&conn, "tok123", "admin", "2099-01-01T00:00:00Z").await.unwrap();
        assert_eq!(session_user(&conn, "tok123").await.as_deref(), Some("admin"));
        assert_eq!(session_user(&conn, "bad").await, None);
    }
    #[tokio::test]
    async fn expired_session_rejected() {
        let conn = open(":memory:", None).await.unwrap();
        seed_admin(&conn).await.unwrap();
        create_session(&conn, "old", "admin", "2000-01-01T00:00:00Z").await.unwrap();
        assert_eq!(session_user(&conn, "old").await, None);
    }
    #[tokio::test]
    async fn change_password_clears_sessions() {
        let conn = open(":memory:", None).await.unwrap();
        seed_admin(&conn).await.unwrap();
        create_session(&conn, "tok", "admin", "2099-01-01T00:00:00Z").await.unwrap();
        assert!(!change_password(&conn, "admin", "wrong", "newpass1").await.unwrap());
        assert!(change_password(&conn, "admin", "admin123", "newpass1").await.unwrap());
        assert!(!verify_login(&conn, "admin", "admin123").await);
        assert!(verify_login(&conn, "admin", "newpass1").await);
        assert_eq!(session_user(&conn, "tok").await, None);
    }
}
