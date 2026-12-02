use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Site {
    pub id: i64,
    pub url: String,
    pub expected_status: Option<i32>,
    pub keyword: Option<String>,
    pub created_at: Timestamp,
}
