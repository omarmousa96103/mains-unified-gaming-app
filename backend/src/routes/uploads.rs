//! Picture uploads: avatars, banners, pictures in posts, and Premium Top 4 posters.
//!
//! Every picture is decoded and saved again by the server. That strips hidden data such as
//! GPS location from phone photos, and rejects files that only pretend to be pictures.
//! Sizes are fixed per use (avatars are square, banners 3:1, posters 2:3).
//! Video clips go through ffmpeg instead (see clips.rs).
//! Animated GIF banners are a Premium feature and are kept as they are (up to 6 MB).

use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    Json,
};
use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    clips::{self, MAX_CLIP_BYTES},
    error::{AppError, AppResult},
    AppState,
};

const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_GIF_BYTES: usize = 6 * 1024 * 1024;

#[derive(Serialize)]
pub struct Uploaded {
    pub id: Uuid,
    pub url: String,
    pub width: u32,
    pub height: u32,
}

/// How each kind of upload is shaped: (width, height, crop to exactly that shape?)
fn shape(purpose: &str) -> Option<(u32, u32, bool)> {
    match purpose {
        "avatar" => Some((512, 512, true)),
        "banner" => Some((1500, 500, true)),
        "poster" => Some((600, 900, true)),
        "post" => Some((2048, 2048, false)),
        _ => None,
    }
}

pub struct Processed {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
    pub ext: &'static str,
    pub width: u32,
    pub height: u32,
}

/// Decodes, resizes and re-encodes a picture. Pure function (easy to test).
pub fn process(data: &[u8], purpose: &str, allow_gif: bool) -> Result<Processed, &'static str> {
    let (w, h, crop) = shape(purpose).ok_or("Unknown upload type")?;
    let format = image::guess_format(data).map_err(|_| "That file isn't a picture we can read (use JPG, PNG, WebP or GIF)")?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Gif) {
        return Err("Use a JPG, PNG, WebP or GIF picture");
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);

    // Animated GIF banners (Premium): keep the animation, just check it's a real GIF of sane size.
    if format == ImageFormat::Gif && purpose == "banner" && allow_gif {
        if data.len() > MAX_GIF_BYTES {
            return Err("GIF banners can be up to 6 MB");
        }
        let (gw, gh) = reader.into_dimensions().map_err(|_| "That GIF looks broken")?;
        if gw < 300 || gh < 100 {
            return Err("GIF banners need to be at least 300×100");
        }
        return Ok(Processed { bytes: data.to_vec(), content_type: "image/gif", ext: "gif", width: gw, height: gh });
    }

    let img = reader.decode().map_err(|_| "That picture looks broken or is too big")?;
    let img: DynamicImage = if crop {
        img.resize_to_fill(w, h, FilterType::Lanczos3)
    } else if img.width() > w || img.height() > h {
        img.resize(w, h, FilterType::Lanczos3)
    } else {
        img
    };
    let (width, height) = img.dimensions();
    let mut out = std::io::Cursor::new(Vec::new());
    // Keep transparency for PNGs that use it (e.g. logos), otherwise JPEG for small files.
    let (content_type, ext) = if img.color().has_alpha() && format == ImageFormat::Png && purpose != "banner" {
        img.write_to(&mut out, ImageFormat::Png).map_err(|_| "Couldn't save the picture")?;
        ("image/png", "png")
    } else {
        let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        enc.encode_image(&rgb).map_err(|_| "Couldn't save the picture")?;
        ("image/jpeg", "jpg")
    };
    Ok(Processed { bytes: out.into_inner(), content_type, ext, width, height })
}

/// POST /uploads (multipart: `purpose` = avatar|banner|post|poster, `file`)
pub async fn upload(State(state): State<AppState>, user: CurrentUser, mut form: Multipart) -> AppResult<Json<Uploaded>> {
    let mut purpose: Option<String> = None;
    let mut data: Option<Vec<u8>> = None;
    while let Some(field) = form.next_field().await.map_err(|_| AppError::bad("BAD_UPLOAD", "Couldn't read the upload"))? {
        match field.name() {
            Some("purpose") => purpose = Some(field.text().await.unwrap_or_default()),
            Some("file") => {
                // The website sends `purpose` first, so pictures over 10 MB stop here.
                let clip = purpose.as_deref() == Some("clip");
                let (max, message) = if clip { (MAX_CLIP_BYTES, "Clips can be up to 60 MB") } else { (MAX_BYTES, "Pictures can be up to 10 MB") };
                let mut field = field;
                let mut bytes = Vec::new();
                while let Some(chunk) = field.chunk().await.map_err(|_| AppError::bad("TOO_BIG", message))? {
                    if bytes.len() + chunk.len() > max {
                        return Err(AppError::bad("TOO_BIG", message));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                data = Some(bytes);
            }
            _ => {}
        }
    }
    let purpose = purpose.ok_or(AppError::bad("BAD_UPLOAD", "Missing purpose"))?;
    let data = data.ok_or(AppError::bad("BAD_UPLOAD", "Missing file"))?;
    if purpose != "clip" && shape(&purpose).is_none() {
        return Err(AppError::bad("BAD_UPLOAD", "Unknown upload type"));
    }

    let (premium, recent): (bool, i64) = sqlx::query_as(
        "SELECT is_premium($1), (SELECT count(*) FROM uploads WHERE user_id = $1 AND created_at > now() - interval '1 hour')",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    if recent >= 60 {
        return Err(AppError::bad("SLOW_DOWN", "That's a lot of uploads. Try again in a bit."));
    }
    if purpose == "poster" && !premium {
        return Err(AppError::bad("PREMIUM_REQUIRED", "Custom posters come with Premium"));
    }
    if purpose == "banner" && image::guess_format(&data).ok() == Some(ImageFormat::Gif) && !premium {
        return Err(AppError::bad("PREMIUM_REQUIRED", "Animated GIF banners come with Premium"));
    }

    if purpose == "clip" {
        let (clips,): (i64,) = sqlx::query_as("SELECT count(*) FROM uploads WHERE user_id = $1 AND purpose = 'clip' AND created_at > now() - interval '1 hour'")
            .bind(user.id)
            .fetch_one(&state.db)
            .await?;
        if clips >= 10 {
            return Err(AppError::bad("SLOW_DOWN", "You can upload 10 clips an hour. Try again later."));
        }
    }
    let processed = if purpose == "clip" {
        let c = clips::process(data).await.map_err(|m| AppError::bad("BAD_CLIP", m))?;
        Processed { bytes: c.bytes, content_type: "video/mp4", ext: "mp4", width: c.width, height: c.height }
    } else {
        let p = purpose.clone();
        tokio::task::spawn_blocking(move || process(&data, &p, premium))
            .await
            .map_err(|e| AppError::Internal(e.into()))?
            .map_err(|m| AppError::bad("BAD_PICTURE", m))?
    };

    let id = Uuid::new_v4();
    let key = format!("{purpose}/{}/{id}.{}", user.id, processed.ext);
    let bytes = processed.bytes.len() as i32;
    let url = state.storage.put(&key, processed.content_type, processed.bytes).await?;
    sqlx::query(
        "INSERT INTO uploads (id, user_id, purpose, storage_key, url, content_type, bytes, width, height)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(user.id)
    .bind(&purpose)
    .bind(&key)
    .bind(&url)
    .bind(processed.content_type)
    .bind(bytes)
    .bind(processed.width as i32)
    .bind(processed.height as i32)
    .execute(&state.db)
    .await?;
    Ok(Json(Uploaded { id, url, width: processed.width, height: processed.height }))
}

/// Marks an upload as used and returns its address. It must belong to the player and be of
/// the right kind.
pub async fn claim(state: &AppState, user: Uuid, upload: Uuid, purpose: &str) -> AppResult<String> {
    let row: Option<(String,)> = sqlx::query_as(
        "UPDATE uploads SET used_at = now() WHERE id = $1 AND user_id = $2 AND purpose = $3 RETURNING url",
    )
    .bind(upload)
    .bind(user)
    .bind(purpose)
    .fetch_optional(&state.db)
    .await?;
    row.map(|r| r.0).ok_or(AppError::bad("BAD_UPLOAD", "Upload not found"))
}

/// Claims a picture or clip for a post. Returns its address and kind ("image" or "video").
pub async fn claim_media(state: &AppState, user: Uuid, upload: Uuid) -> AppResult<(String, &'static str)> {
    let row: Option<(String, String)> = sqlx::query_as(
        "UPDATE uploads SET used_at = now() WHERE id = $1 AND user_id = $2 AND purpose IN ('post', 'clip') AND used_at IS NULL RETURNING url, purpose",
    )
    .bind(upload)
    .bind(user)
    .fetch_optional(&state.db)
    .await?;
    let (url, purpose) = row.ok_or(AppError::bad("BAD_UPLOAD", "Upload not found"))?;
    Ok((url, if purpose == "clip" { "video" } else { "image" }))
}

/// Lets an old picture be cleaned up once nothing uses it anymore.
pub async fn release(state: &AppState, user: Uuid, url: Option<String>) -> AppResult<()> {
    if let Some(url) = url {
        sqlx::query("UPDATE uploads SET used_at = NULL WHERE user_id = $1 AND url = $2").bind(user).bind(url).execute(&state.db).await?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct SetPicture {
    /// null removes the picture.
    pub upload_id: Option<Uuid>,
}

/// PUT /me/avatar and PUT /me/banner
pub async fn set_avatar(State(state): State<AppState>, user: CurrentUser, Json(b): Json<SetPicture>) -> AppResult<StatusCode> {
    set_picture(&state, user.id, "avatar", b.upload_id).await
}
pub async fn set_banner(State(state): State<AppState>, user: CurrentUser, Json(b): Json<SetPicture>) -> AppResult<StatusCode> {
    set_picture(&state, user.id, "banner", b.upload_id).await
}

async fn set_picture(state: &AppState, user: Uuid, which: &str, upload: Option<Uuid>) -> AppResult<StatusCode> {
    let column = if which == "avatar" { "avatar_url" } else { "banner_url" };
    let (old,): (Option<String>,) = sqlx::query_as(&format!("SELECT {column} FROM users WHERE id = $1")).bind(user).fetch_one(&state.db).await?;
    let new = match upload {
        Some(id) => Some(claim(state, user, id, which).await?),
        None => None,
    };
    sqlx::query(&format!("UPDATE users SET {column} = $2 WHERE id = $1")).bind(user).bind(&new).execute(&state.db).await?;
    if old != new {
        release(state, user, old).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// PUT /me/top4/{position}/poster (Premium)
pub async fn set_poster(State(state): State<AppState>, user: CurrentUser, Path(position): Path<i16>, Json(b): Json<SetPicture>) -> AppResult<StatusCode> {
    let (premium,): (bool,) = sqlx::query_as("SELECT is_premium($1)").bind(user.id).fetch_one(&state.db).await?;
    if !premium && b.upload_id.is_some() {
        return Err(AppError::bad("PREMIUM_REQUIRED", "Custom posters come with Premium"));
    }
    let old: Option<(Option<String>,)> = sqlx::query_as("SELECT poster_url FROM top_games WHERE user_id = $1 AND position = $2")
        .bind(user.id)
        .bind(position)
        .fetch_optional(&state.db)
        .await?;
    let Some((old,)) = old else {
        return Err(AppError::NotFound("No game in that Top 4 slot"));
    };
    let new = match b.upload_id {
        Some(id) => Some(claim(&state, user.id, id, "poster").await?),
        None => None,
    };
    sqlx::query("UPDATE top_games SET poster_url = $3 WHERE user_id = $1 AND position = $2")
        .bind(user.id)
        .bind(position)
        .bind(&new)
        .execute(&state.db)
        .await?;
    if old != new {
        release(&state, user.id, old).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Runs hourly: deletes uploads nobody used within a day (abandoned or replaced pictures).
pub async fn cleanup_loop(state: AppState) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let old: Result<Vec<(Uuid, String)>, _> = sqlx::query_as(
            "SELECT id, storage_key FROM uploads WHERE used_at IS NULL AND created_at < now() - interval '1 day' LIMIT 500",
        )
        .fetch_all(&state.db)
        .await;
        let Ok(old) = old else { continue };
        for (id, key) in old {
            if let Err(e) = state.storage.delete(&key).await {
                tracing::warn!("couldn't delete upload {key}: {e}");
                continue;
            }
            let _ = sqlx::query("DELETE FROM uploads WHERE id = $1").bind(id).execute(&state.db).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::process;
    use image::{ImageFormat, Rgb, RgbImage};

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(w, h, |x, y| Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Jpeg).unwrap();
        out.into_inner()
    }

    #[test]
    fn avatars_become_512_squares() {
        let p = process(&jpeg(1200, 800), "avatar", false).unwrap();
        assert_eq!((p.width, p.height), (512, 512));
        assert_eq!(p.content_type, "image/jpeg");
    }

    #[test]
    fn post_pictures_keep_their_shape_and_shrink() {
        let p = process(&jpeg(4000, 1000), "post", false).unwrap();
        assert_eq!((p.width, p.height), (2048, 512));
        let small = process(&jpeg(300, 200), "post", false).unwrap();
        assert_eq!((small.width, small.height), (300, 200));
    }

    #[test]
    fn rejects_files_that_are_not_pictures() {
        assert!(process(b"<html>not a picture</html>", "avatar", false).is_err());
    }
}
