use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SiteCheck {
    pub id: i64,
    pub url: String,
    pub status: Option<i32>,
    pub response_ms: i64,
    pub keyword_found: Option<bool>,
    pub cert_expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

const SLOW_MS: i64 = 1000;
const CERT_WARN_DAYS: i64 = 14;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Up,
    Degraded,
    Down,
}

impl Health {
    fn classify(
        status: Option<i32>,
        response_ms: i64,
        expected: Option<i32>,
        keyword_found: Option<bool>,
        cert_days_left: Option<i64>,
    ) -> Self {
        let acceptable = match (status, expected) {
            (None, _) => false,
            (Some(status), Some(expected)) => status == expected,
            (Some(status), None) => status < 400,
        };

        if !acceptable || keyword_found == Some(false) || cert_days_left.is_some_and(|days| days < 0) {
            Health::Down
        } else if response_ms >= SLOW_MS || cert_days_left.is_some_and(|days| days < CERT_WARN_DAYS) {
            Health::Degraded
        } else {
            Health::Up
        }
    }
}

impl SiteCheck {
    /// `expected` is the status the site is configured to return, if any.
    pub fn health(&self, expected: Option<i32>) -> Health {
        Health::classify(self.status, self.response_ms, expected, self.keyword_found, self.cert_days_left())
    }

    /// Whole days from this check until the certificate expires, negative once it has.
    pub fn cert_days_left(&self) -> Option<i64> {
        let expires = self.cert_expires_at?.as_second();

        Some((expires - self.created_at.as_second()).div_euclid(SECONDS_PER_DAY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_health_at_the_boundaries() {
        let up = |status, ms| Health::classify(status, ms, None, None, None);

        assert_eq!(up(Some(200), 999), Health::Up);
        assert_eq!(up(Some(200), 1000), Health::Degraded);
        assert_eq!(up(Some(399), 10), Health::Up);
        assert_eq!(up(Some(400), 10), Health::Down);
        assert_eq!(up(Some(503), 5000), Health::Down);
        assert_eq!(up(None, 0), Health::Down);
    }

    #[test]
    fn expectations_override_the_default_rules() {
        assert_eq!(Health::classify(Some(404), 10, Some(404), None, None), Health::Up);
        assert_eq!(Health::classify(Some(200), 10, Some(404), None, None), Health::Down);
        assert_eq!(Health::classify(Some(200), 10, None, Some(true), None), Health::Up);
        assert_eq!(Health::classify(Some(200), 10, None, Some(false), None), Health::Down);
        assert_eq!(Health::classify(Some(200), 2000, Some(200), Some(true), None), Health::Degraded);
    }

    #[test]
    fn an_expiring_certificate_degrades_and_an_expired_one_is_down() {
        let tls = |days| Health::classify(Some(200), 10, None, None, days);

        assert_eq!(tls(None), Health::Up);
        assert_eq!(tls(Some(CERT_WARN_DAYS)), Health::Up);
        assert_eq!(tls(Some(CERT_WARN_DAYS - 1)), Health::Degraded);
        assert_eq!(tls(Some(0)), Health::Degraded);
        assert_eq!(tls(Some(-1)), Health::Down);
    }
}
