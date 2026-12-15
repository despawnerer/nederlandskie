use std::sync::Arc;

use askama::Template;
use atrium_api::types::string::Did;
use axum::extract::{Form, Query, State};
use axum::response::Html;
use serde::Deserialize;

use nederlandskie_core::services::{Bluesky, Database};

use crate::errors::AppError;

#[derive(Template)]
#[template(path = "admin/profiles.html")]
struct ProfilesTemplate {
    query: String,
    notice: Option<String>,
    error: Option<String>,
    profile: Option<ProfileView>,
}

struct ProfileView {
    did: String,
    display_name: Option<String>,
    description: Option<String>,
    in_database: bool,
    first_seen_at: Option<String>,
    has_been_processed: bool,
    country: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    q: String,
}

pub async fn search(
    State(database): State<Arc<Database>>,
    State(bluesky): State<Arc<Bluesky>>,
    Query(params): Query<SearchParams>,
) -> Result<Html<String>, AppError> {
    let query = params.q.trim().to_owned();

    let mut page = ProfilesTemplate {
        query: query.clone(),
        notice: None,
        error: None,
        profile: None,
    };

    if !query.is_empty() {
        match resolve_did(&bluesky, &query).await {
            Ok(did) => page.profile = Some(load_profile(&database, &bluesky, &did).await?),
            Err(message) => page.error = Some(message),
        }
    }

    Ok(Html(page.render()?))
}

#[derive(Deserialize)]
pub struct SetCountryForm {
    did: String,
    country: String,
}

pub async fn set_country(
    State(database): State<Arc<Database>>,
    State(bluesky): State<Arc<Bluesky>>,
    Form(form): Form<SetCountryForm>,
) -> Result<Html<String>, AppError> {
    let did = form
        .did
        .trim()
        .parse::<Did>()
        .map_err(|e| AppError::BadRequest(format!("Invalid DID: {e}")))?
        .to_string();

    let country = form.country.trim().to_ascii_lowercase();
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(AppError::BadRequest(format!(
            "Country must be a two-letter code, got '{}'",
            form.country
        )));
    }

    database.force_profile_country(&did, &country).await?;

    let page = ProfilesTemplate {
        query: did.clone(),
        notice: Some(format!("Saved '{country}' as the country for {did}")),
        error: None,
        profile: Some(load_profile(&database, &bluesky, &did).await?),
    };

    Ok(Html(page.render()?))
}

/// Turns whatever was typed into the search box (a DID, a handle, an @handle
/// or a bsky.app profile link) into a DID.
async fn resolve_did(bluesky: &Bluesky, query: &str) -> Result<String, String> {
    let query = query
        .trim_start_matches("https://bsky.app/profile/")
        .trim_start_matches('@')
        .trim_end_matches('/');

    if query.starts_with("did:") {
        return query
            .parse::<Did>()
            .map(|did| did.to_string())
            .map_err(|e| format!("Invalid DID: {e}"));
    }

    match bluesky.resolve_handle(query).await {
        Ok(Some(did)) => Ok(did),
        Ok(None) => Err(format!("No such user: {query}")),
        Err(e) => Err(format!("Could not resolve handle '{query}': {e}")),
    }
}

async fn load_profile(
    database: &Database,
    bluesky: &Bluesky,
    did: &str,
) -> Result<ProfileView, AppError> {
    let stored = database.fetch_profile(did).await?;

    // Only used as context for deciding on the country, so failing to fetch
    // it from Bluesky shouldn't prevent anything else from working
    let details = bluesky.fetch_profile_details(did).await.ok().flatten();

    Ok(ProfileView {
        did: did.to_owned(),
        display_name: details.as_ref().and_then(|d| d.display_name.clone()),
        description: details.as_ref().and_then(|d| d.description.clone()),
        in_database: stored.is_some(),
        first_seen_at: stored
            .as_ref()
            .and_then(|p| p.first_seen_at)
            .map(|d| d.format("%B %-d, %Y at %H:%M UTC").to_string()),
        has_been_processed: stored.as_ref().is_some_and(|p| p.has_been_processed),
        country: stored.and_then(|p| p.likely_country_of_living),
    })
}
