use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SiteCheck {
    pub id: i64,
    pub url: String,
    pub status: Option<i32>,
    pub response_ms: i64,
    pub created_at: Timestamp,
}

const SLOW_MS: i64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Up,
    Degraded,
    Down,
}

impl Health {
    fn classify(status: Option<i32>, response_ms: i64) -> Self {
        match status {
            None => Health::Down,
            Some(status) if status >= 400 => Health::Down,
            Some(_) if response_ms >= SLOW_MS => Health::Degraded,
            Some(_) => Health::Up,
        }
    }
}

impl SiteCheck {
    pub fn health(&self) -> Health {
        Health::classify(self.status, self.response_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_health_at_the_boundaries() {
        assert_eq!(Health::classify(Some(200), 999), Health::Up);
        assert_eq!(Health::classify(Some(200), 1000), Health::Degraded);
        assert_eq!(Health::classify(Some(399), 10), Health::Up);
        assert_eq!(Health::classify(Some(400), 10), Health::Down);
        assert_eq!(Health::classify(Some(503), 5000), Health::Down);
        assert_eq!(Health::classify(None, 0), Health::Down);
    }
}
