use std::path::{Path, PathBuf};
use std::process::Command;
use thiserror::Error;
use tracing::info;

#[derive(Debug, Error)]
pub enum TranscodeError {
    #[error("FFmpeg not found - please install ffmpeg")]
    FfmpegNotFound,
    #[error("Transcode failed: {0}")]
    Failed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn proxy_path_for(video_path: &str) -> PathBuf {
    let p = Path::new(video_path);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    p.with_file_name(format!("{}.hakz.avi", stem))
}

pub fn transcode_to_proxy(video_path: &str) -> Result<String, TranscodeError> {
    let proxy = proxy_path_for(video_path);

    if proxy.exists() {
        info!("Proxy already exists: {}", proxy.display());
        return Ok(proxy.to_string_lossy().into_owned());
    }

    info!("Transcoding to keyframeless proxy: {}", proxy.display());

    let output = Command::new("ffmpeg")
        .args([
            "-i",
            video_path,
            "-vf",
            "scale=640:480",
            "-c:v",
            "mjpeg",
            "-q:v",
            "3",
            "-c:a",
            "pcm_s16le",
            "-ac",
            "1",
            "-y",
            proxy.to_str().unwrap(),
        ])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                TranscodeError::FfmpegNotFound
            } else {
                TranscodeError::Io(e)
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(TranscodeError::Failed(stderr.into_owned()));
    }

    info!("Proxy created: {}", proxy.display());
    Ok(proxy.to_string_lossy().into_owned())
}
