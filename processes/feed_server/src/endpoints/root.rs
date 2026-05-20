use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use axum::response::Html;

use crate::errors::AppError;
use nederlandskie_core::services::Database;

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    total_posts: i64,
    nl_profiles: i64,
    earliest_post_date: Option<String>,
    latest_post_date: Option<String>,
}

pub async fn root(State(database): State<Arc<Database>>) -> Result<Html<String>, AppError> {
    let total_posts = database.count_posts().await?;
    let nl_profiles = database.count_profiles_in_country("nl").await?;
    let (earliest, latest) = database.fetch_post_date_range().await?;

    let rendered = IndexTemplate {
        total_posts,
        nl_profiles,
        earliest_post_date: earliest.map(|d| d.format("%B %-d, %Y at %H:%M UTC").to_string()),
        latest_post_date: latest.map(|d| d.format("%B %-d, %Y at %H:%M UTC").to_string()),
    }
    .render()?;

    Ok(Html(rendered))
}
