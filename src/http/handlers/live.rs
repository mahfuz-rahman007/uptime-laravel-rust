use laravel::http::sse::EventStream;
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::services::LiveFeed;

pub async fn stream(feed: Inject<LiveFeed>) -> EventStream {
    let mut rounds = feed.subscribe();

    EventStream::channel(async move |sender| {
        loop {
            match rounds.recv().await {
                Ok(round) => sender.send(Json(round)).await?,
                // A slow client missed rounds; the next one refreshes everything anyway.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return Ok(()),
            }
        }
    })
}
