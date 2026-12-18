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
    fn expiry_math() {
        let s = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(expiry(s, 1), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(expiry(s, 3), NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());
    }
}
