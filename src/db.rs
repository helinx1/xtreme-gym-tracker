use crate::models::{expiry, Member};
use chrono::NaiveDate;
use sha2::{Digest, Sha256};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS members (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    facebook TEXT NOT NULL DEFAULT '',
    start_date TEXT NOT NULL,
    plan_months INTEGER NOT NULL,
    expiry_date TEXT NOT NULL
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
    // migrations for existing DBs
    let _ = conn.execute("ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'staff'", ()).await;
    let _ = conn.execute("ALTER TABLE sessions ADD COLUMN expires_at TEXT NOT NULL DEFAULT ''", ()).await;
    Ok(conn)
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

pub async fn add(conn: &Conn, name: &str, phone: &str, facebook: &str, start: NaiveDate, plan_months: u32) -> Result<i64, DbError> {
    let exp = expiry(start, plan_months);
    conn.execute(
        "INSERT INTO members (name, phone, facebook, start_date, plan_months, expiry_date) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        libsql::params![name, phone, facebook, start.format("%Y-%m-%d").to_string(), plan_months as i64, exp.format("%Y-%m-%d").to_string()],
    ).await?;
    Ok(conn.last_insert_rowid())
}

pub async fn list(conn: &Conn) -> Result<Vec<Member>, DbError> {
    let mut rows = conn.query("SELECT id, name, phone, facebook, start_date, plan_months, expiry_date FROM members ORDER BY expiry_date ASC", ()).await?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await? {
        out.push(Member {
            id: row.get(0)?, name: row.get(1)?, phone: row.get(2)?, facebook: row.get(3)?,
            start_date: NaiveDate::parse_from_str(&row.get::<String>(4)?, "%Y-%m-%d").unwrap_or_default(),
            plan_months: row.get::<i64>(5)? as u32,
            expiry_date: NaiveDate::parse_from_str(&row.get::<String>(6)?, "%Y-%m-%d").unwrap_or_default(),
        });
    }
    Ok(out)
}

pub async fn get(conn: &Conn, id: i64) -> Result<Option<Member>, DbError> {
    let mut rows = conn.query("SELECT id, name, phone, facebook, start_date, plan_months, expiry_date FROM members WHERE id = ?1", libsql::params![id]).await?;
    if let Some(row) = rows.next().await? {
        return Ok(Some(Member {
            id: row.get(0)?, name: row.get(1)?, phone: row.get(2)?, facebook: row.get(3)?,
            start_date: NaiveDate::parse_from_str(&row.get::<String>(4)?, "%Y-%m-%d").unwrap_or_default(),
            plan_months: row.get::<i64>(5)? as u32,
            expiry_date: NaiveDate::parse_from_str(&row.get::<String>(6)?, "%Y-%m-%d").unwrap_or_default(),
        }));
    }
    Ok(None)
}

pub async fn update_contact(conn: &Conn, id: i64, name: &str, phone: &str, facebook: &str) -> Result<(), DbError> {
    conn.execute("UPDATE members SET name = ?1, phone = ?2, facebook = ?3 WHERE id = ?4", libsql::params![name, phone, facebook, id]).await?;
    Ok(())
}
pub async fn renew(conn: &Conn, id: i64) -> Result<(), DbError> {
    conn.execute("UPDATE members SET expiry_date = date(expiry_date, '+' || plan_months || ' months') WHERE id = ?1", libsql::params![id]).await?;
    Ok(())
}
pub async fn delete(conn: &Conn, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM members WHERE id = ?1", libsql::params![id]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn add_and_list() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        add(&conn, "Juan", "0917", "fb.com/juan", start, 3).await.unwrap();
        let list = list(&conn).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Juan");
        assert_eq!(list[0].expiry_date, NaiveDate::from_ymd_opt(2026, 4, 1).unwrap());
    }
    #[tokio::test]
    async fn renew_extends() {
        let conn = open(":memory:", None).await.unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Ana", "", "", start, 1).await.unwrap();
        renew(&conn, id).await.unwrap();
        let m = list(&conn).await.unwrap().remove(0);
        assert_eq!(m.expiry_date, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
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
