use askama::Template;
use axum::response::Html;

use crate::errors::AppError;

#[derive(Template)]
#[template(path = "admin/dashboard.html")]
struct DashboardTemplate;

pub async fn dashboard() -> Result<Html<String>, AppError> {
    Ok(Html(DashboardTemplate.render()?))
}
