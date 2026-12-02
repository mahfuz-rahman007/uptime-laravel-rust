use laravel::event::Event;

#[derive(Event)]
pub struct SiteWentDown {
    pub site_id: i64,
    pub url: String,
    pub incident_id: i64,
    pub cause: Option<String>,
}

#[derive(Event)]
pub struct SiteRecovered {
    pub site_id: i64,
    pub url: String,
    pub incident_id: i64,
    pub downtime_secs: i64,
}
