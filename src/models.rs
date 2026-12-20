use chrono::{NaiveDate, Utc};

/// Membership validity status derived from days remaining.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Valid,
    ExpiringSoon,
    Expired,
}

/// Classify by days remaining (expiry - today). Expiring soon = within 7 days.
pub fn status_for(days_remaining: i64) -> Status {
    match days_remaining {
        n if n < 0 => Status::Expired,
        n if n <= 7 => Status::ExpiringSoon,
        _ => Status::Valid,
    }
}

/// Expiry = start date + plan length in months.
pub fn expiry(start: NaiveDate, plan_months: u32) -> NaiveDate {
    start
        .checked_add_months(chrono::Months::new(plan_months))
        .unwrap_or(start + chrono::Duration::days(30 * plan_months as i64))
}

#[derive(Debug, Clone)]
pub struct Member {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub facebook: String,
    pub start_date: NaiveDate,
    pub plan_months: u32,
    pub expiry_date: NaiveDate,
}

impl Member {
    pub fn days_remaining(&self) -> i64 {
        (self.expiry_date - Utc::now().date_naive()).num_days()
    }

    pub fn status(&self) -> Status {
        status_for(self.days_remaining())
    }
}

pub fn validate_member(name: &str, phone: &str, plan_months: u32) -> Result<(), &'static str> {
    let name = name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err("Name is required (max 100 chars).");
    }
    if phone.trim().len() > 30 {
        return Err("Phone must be 30 characters or less.");
    }
    if !matches!(plan_months, 1 | 3 | 6 | 12) {
        return Err("Plan must be 1, 3, 6, or 12 months.");
    }
    Ok(())
}

/// Prefix https:// when no scheme was typed, so stored links are clickable.
pub fn normalize_url(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else {
        format!("https://{s}")
    }
}

pub fn status_matches(m: &Member, filter: Option<&str>) -> bool {
    match filter.unwrap_or_default() {
        "valid" => m.status() == Status::Valid,
        "expiring" => m.status() == Status::ExpiringSoon,
        "expired" => m.status() == Status::Expired,
        "" | "all" => true,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_boundaries() {
        assert_eq!(status_for(-1), Status::Expired);
        assert_eq!(status_for(0), Status::ExpiringSoon);
        assert_eq!(status_for(7), Status::ExpiringSoon);
        assert_eq!(status_for(8), Status::Valid);
    }

    #[test]
    fn url_normalization() {
        assert_eq!(normalize_url("fb.com/juan"), "https://fb.com/juan");
        assert_eq!(normalize_url("https://fb.com/juan"), "https://fb.com/juan");
        assert_eq!(normalize_url("  facebook.com/x  "), "https://facebook.com/x");
        assert_eq!(normalize_url(""), "");
        // non-http schemes can't survive: they get an https:// prefix, so no javascript: hrefs
        assert_eq!(normalize_url("javascript:alert(1)"), "https://javascript:alert(1)");
    }

    #[test]
    fn expiry_math() {
        let s = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(expiry(s, 1), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(expiry(s, 3), NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());
    }
}
