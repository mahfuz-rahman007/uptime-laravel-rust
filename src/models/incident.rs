use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Incident {
    pub id: i64,
    pub site_id: i64,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub cause: Option<String>,
}
