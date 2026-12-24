use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

/// Sample NVR. The site recorder is the archive; this process only cuts the requested window.
pub fn clip_from_template(template: &str, start: f64, end: f64, out: &Path) -> Result<PathBuf> {
    if !(template.starts_with("http://") || template.starts_with("https://") || template.starts_with("rtsp://")) {
        bail!("playback template must be an http or rtsp URL");
    }
    let url = template
        .replace("{start}", &format!("{start:.3}"))
        .replace("{end}", &format!("{end:.3}"))
        .replace("{duration}", &format!("{:.3}", (end - start).max(0.5)));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let status = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            &url,
            "-t",
            "20",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "28",
            "-movflags",
            "+faststart",
            out.to_str().context("clip path")?,
        ])
        .status()
        .context("ffmpeg template clip")?;
    if !status.success() {
        bail!("the recorder did not return that window");
    }
    Ok(out.to_path_buf())
}

pub fn clip_window(media: &Path, start: f64, end: f64, out: &Path) -> Result<PathBuf> {
    if end <= start {
        bail!("clip end must be after start");
    }
    let start = start.max(0.0);
    let duration = (end - start).min(20.0);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let status = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-ss",
            &format!("{start:.3}"),
            "-i",
            media.to_str().context("media path")?,
            "-t",
            &format!("{duration:.3}"),
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "28",
            "-movflags",
            "+faststart",
            out.to_str().context("clip path")?,
        ])
        .status()
        .context("ffmpeg clip")?;
    if !status.success() {
        bail!("ffmpeg could not cut the NVR window");
    }
    Ok(out.to_path_buf())
}

pub fn still_frames(media: &Path, start: f64, count: usize, dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for i in 0..count {
        let t = start + i as f64 * 0.6;
        let path = dir.join(format!("frame_{i}.jpg"));
        let status = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                &format!("{t:.3}"),
                "-i",
                media.to_str().unwrap(),
                "-frames:v",
                "1",
                "-q:v",
                "4",
                path.to_str().unwrap(),
            ])
            .status()?;
        if status.success() && path.exists() {
            paths.push(path);
        }
    }
    Ok(paths)
}
