use crate::models::{expiry, Member};
use chrono::NaiveDate;
use rusqlite::{params, Connection};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS members (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    facebook TEXT NOT NULL DEFAULT '',
    start_date TEXT NOT NULL,
    plan_months INTEGER NOT NULL,
    expiry_date TEXT NOT NULL
);";

pub const AUTH_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    salt TEXT NOT NULL,
    password_hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    token TEXT PRIMARY KEY,
    username TEXT NOT NULL
);";

use sha2::{Digest, Sha256};

fn hash(salt: &str, password: &str) -> String {
    Sha256::digest(format!("{salt}{password}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn random_token() -> String {
    random_hex(16)
}

fn random_hex(n: usize) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut x = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            format!("{:x}", x as u8)
        })
        .collect()
}

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(AUTH_SCHEMA)?;
    Ok(conn)
}

/// Seed the default admin account if no users exist.
pub fn seed_admin(conn: &Connection) -> rusqlite::Result<()> {
    let count: i64 =
        conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    let salt = random_hex(8);
    let hashed = hash(&salt, "admin123");
    conn.execute(
        "INSERT INTO users (username, salt, password_hash) VALUES ('admin', ?1, ?2)",
        params![salt, hashed],
    )?;
    Ok(())
}

pub fn verify_login(conn: &Connection, username: &str, password: &str) -> bool {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT salt, password_hash FROM users WHERE username = ?1",
            params![username],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    matches!(row, Some((salt, h)) if hash(&salt, password) == h)
}

pub fn create_session(conn: &Connection, token: &str, username: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO sessions (token, username) VALUES (?1, ?2)",
        params![token, username],
    )?;
    Ok(())
}

pub fn session_user(conn: &Connection, token: &str) -> Option<String> {
    conn.query_row(
        "SELECT username FROM sessions WHERE token = ?1",
        params![token],
        |r| r.get(0),
    )
    .ok()
}

pub fn add(
    conn: &Connection,
    name: &str,
    phone: &str,
    facebook: &str,
    start: NaiveDate,
    plan_months: u32,
) -> rusqlite::Result<i64> {
    let exp = expiry(start, plan_months);
    conn.execute(
        "INSERT INTO members (name, phone, facebook, start_date, plan_months, expiry_date)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            name,
            phone,
            facebook,
            start.format("%Y-%m-%d").to_string(),
            plan_months as i64,
            exp.format("%Y-%m-%d").to_string()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Member>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, phone, facebook, start_date, plan_months, expiry_date
         FROM members ORDER BY expiry_date ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Member {
            id: row.get(0)?,
            name: row.get(1)?,
            phone: row.get(2)?,
            facebook: row.get(3)?,
            start_date: NaiveDate::parse_from_str(&row.get::<_, String>(4)?, "%Y-%m-%d")
                .unwrap_or_default(),
            plan_months: row.get::<_, i64>(5)? as u32,
            expiry_date: NaiveDate::parse_from_str(&row.get::<_, String>(6)?, "%Y-%m-%d")
                .unwrap_or_default(),
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Member>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, phone, facebook, start_date, plan_months, expiry_date
         FROM members WHERE id = ?1",
    )?;
    let mut rows = stmt.query_map(params![id], |row| {
        Ok(Member {
            id: row.get(0)?,
            name: row.get(1)?,
            phone: row.get(2)?,
            facebook: row.get(3)?,
            start_date: NaiveDate::parse_from_str(&row.get::<_, String>(4)?, "%Y-%m-%d")
                .unwrap_or_default(),
            plan_months: row.get::<_, i64>(5)? as u32,
            expiry_date: NaiveDate::parse_from_str(&row.get::<_, String>(6)?, "%Y-%m-%d")
                .unwrap_or_default(),
        })
    })?;
    rows.next().transpose()
}

pub fn update_contact(
    conn: &Connection,
    id: i64,
    name: &str,
    phone: &str,
    facebook: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE members SET name = ?1, phone = ?2, facebook = ?3 WHERE id = ?4",
        params![name, phone, facebook, id],
    )?;
    Ok(())
}

pub fn renew(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE members SET expiry_date = date(expiry_date, '+' || plan_months || ' months')
         WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM members WHERE id = ?1", params![id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_list() {
        let conn = open(":memory:").unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        add(&conn, "Juan", "0917", "fb.com/juan", start, 3).unwrap();
        let list = list(&conn).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Juan");
        assert_eq!(
            list[0].expiry_date,
            NaiveDate::from_ymd_opt(2026, 4, 1).unwrap()
        );
    }

    #[test]
    fn renew_extends() {
        let conn = open(":memory:").unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let id = add(&conn, "Ana", "", "", start, 1).unwrap();
        renew(&conn, id).unwrap();
        let m = list(&conn).unwrap().remove(0);
        assert_eq!(m.expiry_date, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
    }

    #[test]
    fn admin_login() {
        let conn = open(":memory:").unwrap();
        seed_admin(&conn).unwrap();
        assert!(verify_login(&conn, "admin", "admin123"));
        assert!(!verify_login(&conn, "admin", "wrong"));
        assert!(!verify_login(&conn, "nobody", "admin123"));
        create_session(&conn, "tok123", "admin").unwrap();
        assert_eq!(session_user(&conn, "tok123").as_deref(), Some("admin"));
        assert_eq!(session_user(&conn, "bad"), None);
    }
}
