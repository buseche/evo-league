//! Wire shape (camelCase) of the branding metadata.
use serde::Serialize;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BrandingRow {
    pub site_name: String,
    pub has_logo: i64,
    pub logo_etag: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LogoMeta {
    pub logo_mime: String,
    pub logo_etag: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BrandingView {
    pub site_name: String,
    pub has_logo: bool,
    pub logo_version: Option<String>,
}

impl From<BrandingRow> for BrandingView {
    fn from(r: BrandingRow) -> Self {
        let has_logo = r.has_logo != 0;
        Self {
            site_name: r.site_name,
            has_logo,
            logo_version: if has_logo { r.logo_etag } else { None },
        }
    }
}

impl Default for BrandingView {
    fn default() -> Self {
        Self {
            site_name: "evo-League".into(),
            has_logo: false,
            logo_version: None,
        }
    }
}
