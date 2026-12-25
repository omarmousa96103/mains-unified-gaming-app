//! Short video clips for posts, prepared with ffmpeg.
//!
//! Phones record in formats many browsers can't play and hide the GPS location in the file, so every
//! clip is converted to a plain MP4 (H.264, up to 720p, 60 seconds) without any hidden data.
//! Safety: ffmpeg may only open the one uploaded file, only as MP4/MOV/WebM/MKV, with a time limit,
//! and clips are converted one at a time so uploads can't use up the whole server.

use std::{path::Path, process::Stdio, time::Duration};

use tokio::{process::Command, sync::Semaphore, time::timeout};

pub const MAX_CLIP_BYTES: usize = 60 * 1024 * 1024;
const MAX_SECONDS: f64 = 60.5;
const FORMATS: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm";

static ONE_AT_A_TIME: Semaphore = Semaphore::const_new(1);

pub struct Clip {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Err holds a message for the player.
pub async fn process(data: Vec<u8>) -> Result<Clip, &'static str> {
    if !looks_like_video(&data) {
        return Err("Use an MP4, MOV or WebM video");
    }
    let _turn = timeout(Duration::from_secs(90), ONE_AT_A_TIME.acquire())
        .await
        .map_err(|_| "Lots of clips are being uploaded right now. Try again in a minute.")?
        .map_err(|_| "Couldn't process the clip")?;
    let dir = std::env::temp_dir().join(format!("mains-clip-{}", uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&dir).await.map_err(|_| "Couldn't process the clip")?;
    let result = convert(&dir, data).await;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    result
}

fn looks_like_video(d: &[u8]) -> bool {
    d.len() > 12 && (&d[4..8] == b"ftyp" || d.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]))
}

async fn convert(dir: &Path, data: Vec<u8>) -> Result<Clip, &'static str> {
    let (input, output) = (dir.join("in"), dir.join("out.mp4"));
    tokio::fs::write(&input, data).await.map_err(|_| "Couldn't process the clip")?;
    let (_, _, seconds) = probe(&input).await?;
    if seconds > MAX_SECONDS {
        return Err("Clips can be up to 60 seconds");
    }
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-protocol_whitelist", "file", "-format_whitelist", FORMATS, "-i"])
        .arg(&input)
        .args(["-t", "60", "-map", "0:v:0", "-map", "0:a:0?", "-map_metadata", "-1", "-map_chapters", "-1", "-sn", "-dn"])
        .args(["-vf", "scale='if(gt(iw,ih),min(1280,iw),-2)':'if(gt(iw,ih),-2,min(1280,ih))',scale=trunc(iw/2)*2:trunc(ih/2)*2,fps=30"])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-maxrate", "2500k", "-bufsize", "5000k", "-pix_fmt", "yuv420p"])
        .args(["-c:a", "aac", "-b:a", "128k", "-ac", "2", "-movflags", "+faststart", "-f", "mp4"])
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let out = timeout(Duration::from_secs(180), cmd.output()).await.map_err(|_| "That clip took too long to process")?.map_err(missing_tool)?;
    if !out.status.success() {
        tracing::warn!("ffmpeg: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or_default());
        return Err("That video looks broken. Try another one.");
    }
    let (width, height, _) = probe(&output).await?;
    let bytes = tokio::fs::read(&output).await.map_err(|_| "Couldn't process the clip")?;
    Ok(Clip { bytes, width, height })
}

fn missing_tool(e: std::io::Error) -> &'static str {
    tracing::error!("ffmpeg isn't installed on this server: {e}");
    "Video clips aren't switched on yet"
}

/// Width, height and length in seconds.
async fn probe(file: &Path) -> Result<(u32, u32, f64), &'static str> {
    let mut cmd = Command::new("ffprobe");
    cmd.args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", FORMATS])
        .args(["-select_streams", "v:0", "-show_entries", "stream=width,height:format=duration", "-of", "json"])
        .arg(file)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let out = timeout(Duration::from_secs(20), cmd.output()).await.map_err(|_| "That clip took too long to process")?.map_err(missing_tool)?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "That video looks broken. Try another one.")?;
    let dim = |k: &str| v.pointer(&format!("/streams/0/{k}")).and_then(|x| x.as_u64()).map(|x| x as u32);
    let seconds = v.pointer("/format/duration").and_then(|d| d.as_str()).and_then(|d| d.parse().ok());
    match (dim("width"), dim("height"), seconds) {
        (Some(w), Some(h), Some(s)) if w > 0 && h > 0 && w <= 8192 && h <= 8192 => Ok((w, h, s)),
        // Screen recordings made in a browser often don't state their length; the 60 s cut still applies.
        (Some(w), Some(h), None) if w <= 8192 && h <= 8192 => Ok((w, h, 0.0)),
        _ => Err("That video looks broken. Try another one."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_video_containers() {
        assert!(looks_like_video(b"\0\0\0\x18ftypmp42\0\0\0\0"));
        assert!(!looks_like_video(b"#EXTM3U\nfile:///etc/passwd"));
        assert!(!looks_like_video(b"<svg xmlns='x'></svg>"));
    }
}
