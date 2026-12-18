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

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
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
}
