//! Boundary rules for emblem endpoints: PNG sniffing and the confirm request.
use std::collections::HashSet;

use serde::Deserialize;

use super::url::AllowedUrl;
use crate::error::AppError;

/// 700 px PNGs from the site weigh 20-80 KB; 2 MB leaves ample room and stays under the 4 MB
/// default max_allowed_packet of MySQL 5.7.
pub const MAX_EMBLEM_BYTES: usize = 2 * 1024 * 1024;
/// Each item is one download, done sequentially with a pause: bounding the batch bounds the
/// request time and the load on the source site. The UI sends larger imports in chunks.
pub const MAX_CONFIRM_ITEMS: usize = 25;
const MAX_DIMENSION: u32 = 4096;
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Magic bytes plus a sane IHDR. The content is never decoded server-side; this keeps
/// disguised HTML/SVG out and stops absurd dimensions from reaching browsers.
pub fn is_valid_png(b: &[u8]) -> bool {
    if b.len() < 33 || !b.starts_with(&PNG_MAGIC) || &b[12..16] != b"IHDR" {
        return false;
    }
    let dim = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let (w, h) = (dim(16), dim(20));
    (1..=MAX_DIMENSION).contains(&w) && (1..=MAX_DIMENSION).contains(&h)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmBody {
    pub items: Vec<ConfirmItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmItem {
    pub team_index: i64,
    pub source_page_url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidItem {
    pub team_index: i64,
    pub source_page_url: String,
}

fn invalid(msg: &str) -> AppError {
    AppError::Unprocessable(msg.to_string())
}

pub fn validate_items(items: Vec<ConfirmItem>) -> Result<Vec<ValidItem>, AppError> {
    if items.is_empty() {
        return Err(invalid("items must not be empty"));
    }
    if items.len() > MAX_CONFIRM_ITEMS {
        return Err(invalid("too many items in one request (max 25)"));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        if !(0..=i64::from(i32::MAX)).contains(&it.team_index) {
            return Err(invalid("teamIndex is out of range"));
        }
        if !seen.insert(it.team_index) {
            return Err(invalid("duplicate teamIndex"));
        }
        let url = AllowedUrl::parse(&it.source_page_url)
            .ok()
            .filter(|u| !u.is_asset())
            .ok_or_else(|| invalid("sourcePageUrl must be a football-logos.cc page URL"))?;
        out.push(ValidItem {
            team_index: it.team_index,
            source_page_url: url.as_str().to_string(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = PNG_MAGIC.to_vec();
        b.extend_from_slice(&[0, 0, 0, 13]);
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    fn item(i: i64, url: &str) -> ConfirmItem {
        ConfirmItem {
            team_index: i,
            source_page_url: url.into(),
        }
    }

    const PAGE: &str = "https://football-logos.cc/spain/real-madrid/";

    #[test]
    fn png_sniffing() {
        assert!(is_valid_png(&png(700, 700)));
        assert!(!is_valid_png(&png(0, 10)));
        assert!(!is_valid_png(&png(9000, 10)));
        assert!(!is_valid_png(&PNG_MAGIC));
        assert!(!is_valid_png(b"<svg xmlns='http://www.w3.org/2000/svg'/>"));
        assert!(!is_valid_png(&[
            0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(!is_valid_png(b""));
    }

    #[test]
    fn confirm_items_are_validated() {
        let ok = validate_items(vec![item(0, PAGE), item(7, PAGE)]).unwrap();
        assert_eq!(ok.len(), 2);
        assert!(validate_items(vec![]).is_err());
        assert!(validate_items(vec![item(-1, PAGE)]).is_err());
        assert!(validate_items(vec![item(1 << 40, PAGE)]).is_err());
        assert!(validate_items(vec![item(1, PAGE), item(1, PAGE)]).is_err());
        assert!(validate_items(vec![item(1, "https://evil.com/x/")]).is_err());
        assert!(validate_items(vec![item(1, "http://football-logos.cc/x/y/")]).is_err());
        assert!(validate_items(vec![item(1, "https://assets.football-logos.cc/a.png")]).is_err());
        let many = (0..26).map(|i| item(i, PAGE)).collect();
        assert!(validate_items(many).is_err());
        let max = (0..25).map(|i| item(i, PAGE)).collect();
        assert!(validate_items(max).is_ok());
    }
}
