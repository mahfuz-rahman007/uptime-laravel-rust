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
    pub fn classify(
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
        Health::classify(
            self.status,
            self.response_ms,
            expected,
            self.keyword_found,
            self.cert_days_left(),
        )
    }

    /// Whole days from this check until the certificate expires, negative once it has.
    pub fn cert_days_left(&self) -> Option<i64> {
        let expires = self.cert_expires_at?.as_second();

        Some((expires - self.created_at.as_second()).div_euclid(SECONDS_PER_DAY))
    }
}

/// Uptime and latency over a window of checks.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Stats {
    pub checks: usize,
    pub uptime_pct: Option<f64>,
    pub p50_ms: Option<i64>,
    pub p95_ms: Option<i64>,
    pub p99_ms: Option<i64>,
}

impl Stats {
    /// Each item is a check's health and its latency, `None` when nothing answered (so failures don't skew percentiles).
    pub fn from_checks(checks: impl IntoIterator<Item = (Health, Option<i64>)>) -> Self {
        let (mut total, mut not_down) = (0usize, 0usize);
        let mut latencies = Vec::new();

        for (health, ms) in checks {
            total += 1;
            not_down += (health != Health::Down) as usize;
            latencies.extend(ms);
        }
        latencies.sort_unstable();

        // Nearest-rank: the smallest value with at least p% of samples at or below it.
        let percentile = |p: usize| {
            let rank = (p * latencies.len()).div_ceil(100);
            latencies.get(rank.saturating_sub(1)).copied()
        };

        Stats {
            checks: total,
            uptime_pct: (total > 0).then(|| not_down as f64 * 100.0 / total as f64),
            p50_ms: percentile(50),
            p95_ms: percentile(95),
            p99_ms: percentile(99),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_of_no_checks_are_empty() {
        let stats = Stats::from_checks([]);

        assert_eq!(
            stats,
            Stats {
                checks: 0,
                uptime_pct: None,
                p50_ms: None,
                p95_ms: None,
                p99_ms: None
            }
        );
    }

    #[test]
    fn stats_of_a_single_check_use_its_value_everywhere() {
        let stats = Stats::from_checks([(Health::Up, Some(42))]);

        assert_eq!(
            stats,
            Stats {
                checks: 1,
                uptime_pct: Some(100.0),
                p50_ms: Some(42),
                p95_ms: Some(42),
                p99_ms: Some(42)
            }
        );
    }

    #[test]
    fn stats_use_nearest_rank_percentiles() {
        // 1..=100 shuffled: the pN value is N.
        let checks = (1..=100).rev().map(|ms| (Health::Up, Some(ms)));
        let stats = Stats::from_checks(checks);

        assert_eq!(
            (stats.p50_ms, stats.p95_ms, stats.p99_ms),
            (Some(50), Some(95), Some(99))
        );
        // Ten samples: rank ceil(0.5 * 10) = 5th, ceil(0.95 * 10) = 10th.
        let ten = Stats::from_checks((1..=10).map(|ms| (Health::Up, Some(ms * 10))));
        assert_eq!((ten.p50_ms, ten.p95_ms), (Some(50), Some(100)));
    }

    #[test]
    fn only_down_checks_count_against_uptime_and_unanswered_ones_skip_latency() {
        let stats = Stats::from_checks([
            (Health::Up, Some(10)),
            (Health::Degraded, Some(2000)),
            (Health::Down, None),
            (Health::Down, Some(30)),
        ]);

        assert_eq!(stats.uptime_pct, Some(50.0));
        assert_eq!(stats.checks, 4);
        assert_eq!(stats.p50_ms, Some(30));
    }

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
        assert_eq!(
            Health::classify(Some(200), 2000, Some(200), Some(true), None),
            Health::Degraded
        );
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
