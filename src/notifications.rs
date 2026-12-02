use laravel::mail::{Address, Message};
use laravel::notification::ReceivesMail;

/// Whoever is paged when a site changes state.
pub struct OnCall {
    pub email: String,
}

impl ReceivesMail for OnCall {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email))
    }
}

pub struct SiteDownAlert {
    pub url: String,
    pub cause: Option<String>,
}

#[laravel::notification]
impl SiteDownAlert {
    fn mail(&self, _on_call: &OnCall) -> Message {
        Message::new().subject(format!("[DOWN] {}", self.url)).text(format!(
            "{} is down ({}).",
            self.url,
            self.cause.as_deref().unwrap_or("unknown cause")
        ))
    }
}

pub struct SiteRecoveredAlert {
    pub url: String,
    pub downtime_secs: i64,
}

#[laravel::notification]
impl SiteRecoveredAlert {
    fn mail(&self, _on_call: &OnCall) -> Message {
        Message::new()
            .subject(format!("[RECOVERED] {}", self.url))
            .text(format!(
                "{} is back up after {} seconds of downtime.",
                self.url, self.downtime_secs
            ))
    }
}
