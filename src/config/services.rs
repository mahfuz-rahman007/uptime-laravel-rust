use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Alerts {
    /// The on-call address that gets down and recovery emails.
    #[env("ALERT_EMAIL", default = "oncall@example.com")]
    pub email: String,
}
