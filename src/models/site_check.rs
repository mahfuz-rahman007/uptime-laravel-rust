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
