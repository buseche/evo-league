//! Pure rules for avatar uploads: magic-byte sniffing (the client mime is never trusted) and
//! the size cap. SVG and WebP are deliberately not accepted.
use crate::branding::input::etag_of;
use crate::error::AppError;

pub const MAX_AVATAR_BYTES: usize = 512 * 1024;

pub fn detect_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

pub struct ValidAvatar<'a> {
    pub mime: &'static str,
    pub etag: String,
    pub data: &'a [u8],
}

pub fn validate(bytes: &[u8]) -> Result<ValidAvatar<'_>, AppError> {
    if bytes.is_empty() {
        return Err(AppError::Unprocessable("the upload is empty".into()));
    }
    if bytes.len() > MAX_AVATAR_BYTES {
        return Err(AppError::PayloadTooLarge("avatar exceeds 512 KB".into()));
    }
    let mime = detect_mime(bytes)
        .ok_or_else(|| AppError::Unprocessable("avatar must be a PNG, JPEG or GIF".into()))?;
    Ok(ValidAvatar {
        mime,
        etag: etag_of(bytes),
        data: bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_only_png_jpeg_gif() {
        assert_eq!(
            detect_mime(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10]),
            Some("image/png")
        );
        assert_eq!(detect_mime(&[0xFF, 0xD8, 0xFF]), Some("image/jpeg"));
        assert_eq!(detect_mime(b"GIF89a"), Some("image/gif"));
        assert_eq!(detect_mime(b"GIF87a"), Some("image/gif"));
        let webp = [b"RIFF".as_slice(), &[0; 4], b"WEBPVP8 "].concat();
        for bad in [b"".as_slice(), b"<svg/>", b"<html>", &webp, b"GIF8"] {
            assert_eq!(detect_mime(bad), None);
        }
    }

    #[test]
    fn size_cap_is_inclusive() {
        let mut ok = vec![0xFF, 0xD8, 0xFF];
        ok.resize(MAX_AVATAR_BYTES, 0);
        assert!(validate(&ok).is_ok());
        ok.push(0);
        assert_eq!(validate(&ok).err().unwrap().status().as_u16(), 413);
        assert_eq!(validate(&[]).err().unwrap().status().as_u16(), 422);
        assert_eq!(validate(b"nope").err().unwrap().status().as_u16(), 422);
    }
}
