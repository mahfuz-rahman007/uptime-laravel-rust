use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule};

use crate::http::handlers::uptime;
use crate::models::{Site, SiteCheck};
use crate::services::is_public_url;

#[laravel::input(fills = Site)]
#[validate(anyone)]
pub struct StoreSite {
    #[validate(bail, required, max_length(255), url, unique(Site::url), PublicUrl)]
    url: String,
    #[validate(between(100, 599))]
    expected_status: Option<i32>,
    #[validate(max_length(100))]
    keyword: Option<String>,
}

const MAX_SITES: u64 = 100;

pub async fn store(Valid(form): Valid<StoreSite>) -> laravel::Result<Redirect> {
    // Every site is fetched every 30s, so an open endpoint needs a ceiling.
    if Site::query().count().await? >= MAX_SITES {
        return Err(laravel::abort(422));
    }

    create!(Site { ..form }).await?;

    Ok(redirect!(uptime::index))
}

pub async fn destroy(site: Site) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        SiteCheck::query().filter(SiteCheck::url.eq(&site.url)).delete().await?;

        site.delete().await
    })
    .await?;

    Ok(redirect!(uptime::index))
}

struct PublicUrl;

impl ValidationRule for PublicUrl {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(url) if is_public_url(url).await => Ok(()),
            _ => Err(field.reject("Enter the address of a public website, without a username or password.")),
        }
    }
}
