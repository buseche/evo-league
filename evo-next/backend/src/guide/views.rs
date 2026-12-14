//! Wire shapes (camelCase) of the guide.
use serde::Serialize;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuideRow {
    pub title: String,
    pub body_md: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ImageMeta {
    pub mime: String,
    pub etag: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct GuideView {
    pub title: String,
    pub body: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: Option<String>,
}

impl From<GuideRow> for GuideView {
    fn from(r: GuideRow) -> Self {
        Self {
            title: r.title,
            body: r.body_md,
            updated_at: r.updated_at,
        }
    }
}

impl Default for GuideView {
    fn default() -> Self {
        Self {
            title: "Como jugar".into(),
            body: String::new(),
            updated_at: None,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ImageView {
    pub id: u64,
    pub url: String,
}
