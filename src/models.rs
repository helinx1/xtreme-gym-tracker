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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanUnit {
    Months,
    Days,
}

impl PlanUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "months" => Some(Self::Months),
            "days" => Some(Self::Days),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Months => "months",
            Self::Days => "days",
        }
    }
}

/// Expiry = start date + plan length in months (calendar) or days.
pub fn expiry(start: NaiveDate, length: u32, unit: PlanUnit) -> NaiveDate {
    match unit {
        PlanUnit::Months => start
            .checked_add_months(chrono::Months::new(length))
            .unwrap_or(start + chrono::Duration::days(30 * length as i64)),
        PlanUnit::Days => start + chrono::Duration::days(length as i64),
    }
}

#[derive(Debug, Clone)]
pub struct Member {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub facebook: String,
    pub start_date: NaiveDate,
    pub plan_length: u32,
    pub plan_unit: PlanUnit,
    pub expiry_date: NaiveDate,
    pub pending: bool,
    pub requested_by: String,
}

impl Member {
    pub fn days_remaining(&self) -> i64 {
        (self.expiry_date - Utc::now().date_naive()).num_days()
    }

    pub fn status(&self) -> Status {
        status_for(self.days_remaining())
    }

    pub fn plan_text(&self) -> String {
        match (self.plan_unit, self.plan_length) {
            (PlanUnit::Months, 1) => "1 month".to_string(),
            (PlanUnit::Months, n) => format!("{n} months"),
            (PlanUnit::Days, 1) => "1 day".to_string(),
            (PlanUnit::Days, n) => format!("{n} days"),
        }
    }
}

pub fn validate_member(name: &str, phone: &str) -> Result<(), &'static str> {
    let name = name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err("Name is required (max 100 chars).");
    }
    if phone.trim().len() > 30 {
        return Err("Phone must be 30 characters or less.");
    }
    Ok(())
}

pub fn validate_plan(unit: PlanUnit, length: u32) -> Result<(), &'static str> {
    match unit {
        PlanUnit::Months if (1..=60).contains(&length) => Ok(()),
        PlanUnit::Days if (1..=365).contains(&length) => Ok(()),
        PlanUnit::Months => Err("Plan length must be 1 to 60 months."),
        PlanUnit::Days => Err("Plan length must be 1 to 365 days."),
    }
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
        assert_eq!(expiry(s, 1, PlanUnit::Months), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(expiry(s, 3, PlanUnit::Months), NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());
    }

    #[test]
    fn plan_expiry_units() {
        let s = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(expiry(s, 45, PlanUnit::Days), NaiveDate::from_ymd_opt(2026, 3, 17).unwrap());
        assert_eq!(expiry(s, 18, PlanUnit::Months), NaiveDate::from_ymd_opt(2027, 7, 31).unwrap());
    }

    #[test]
    fn plan_validation() {
        assert!(validate_plan(PlanUnit::Months, 1).is_ok());
        assert!(validate_plan(PlanUnit::Months, 60).is_ok());
        assert!(validate_plan(PlanUnit::Months, 0).is_err());
        assert!(validate_plan(PlanUnit::Months, 61).is_err());
        assert!(validate_plan(PlanUnit::Days, 45).is_ok());
        assert!(validate_plan(PlanUnit::Days, 365).is_ok());
        assert!(validate_plan(PlanUnit::Days, 0).is_err());
        assert!(validate_plan(PlanUnit::Days, 366).is_err());
        assert_eq!(PlanUnit::parse("days"), Some(PlanUnit::Days));
        assert_eq!(PlanUnit::parse("weeks"), None);
    }

    #[test]
    fn plan_text() {
        let mk = |length, unit| Member {
            id: 1, name: "x".into(), phone: String::new(), facebook: String::new(),
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), plan_length: length, plan_unit: unit,
            expiry_date: NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(), pending: false, requested_by: String::new(),
        };
        assert_eq!(mk(1, PlanUnit::Months).plan_text(), "1 month");
        assert_eq!(mk(3, PlanUnit::Months).plan_text(), "3 months");
        assert_eq!(mk(1, PlanUnit::Days).plan_text(), "1 day");
        assert_eq!(mk(45, PlanUnit::Days).plan_text(), "45 days");
    }
}
