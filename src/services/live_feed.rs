use laravel::time::Timestamp;
use serde::Serialize;
use tokio::sync::broadcast;

/// What the live wall hears after each check round.
#[derive(Clone, Debug, Serialize)]
pub struct RoundFinished {
    pub finished_at: Timestamp,
    pub sites: usize,
    pub down: usize,
}

/// Fans each round's summary out to every open `/uptime/live` stream.
pub struct LiveFeed(broadcast::Sender<RoundFinished>);

impl LiveFeed {
    pub fn new() -> Self {
        Self(broadcast::channel(16).0)
    }

    pub fn publish(&self, message: RoundFinished) {
        // An error only means no one is listening.
        let _ = self.0.send(message);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RoundFinished> {
        self.0.subscribe()
    }
}

impl Default for LiveFeed {
    fn default() -> Self {
        Self::new()
    }
}
