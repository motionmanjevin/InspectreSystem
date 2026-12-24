use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{Context, Result};
use image::{ImageBuffer, Rgb};

use crate::detect::Detector;
use crate::rules::{event_from, Fired, RuleEngine};
use crate::store::Store;
use crate::track::Tracker;
use crate::types::LiveState;

pub struct Shared {
    pub state: LiveState,
    pub jpeg: Vec<u8>,
    pub store: Store,
    pub archive: PathBuf,
    pub clips: PathBuf,
    pub workflows: std::collections::HashMap<String, bool>,
}

pub fn start(
    shared: Arc<Mutex<Shared>>,
    model: PathBuf,
    kind: String,
    score: f32,
    analyze_fps: f32,
    source: String,
    width: u32,
    height: u32,
) {
    std::thread::spawn(move || {
        if let Err(err) = run(shared, model, kind, score, analyze_fps, source, width, height) {
            tracing::error!("pipeline stopped: {err:#}");
        }
    });
}

fn run(
    shared: Arc<Mutex<Shared>>,
    model: PathBuf,
    kind: String,
    score: f32,
    analyze_fps: f32,
    source: String,
    width: u32,
    height: u32,
) -> Result<()> {
    let live_rtsp = source.starts_with("rtsp://");
    let mut detector = Detector::load(model.to_str().unwrap(), &kind, score)?;
    let mut tracker = Tracker::new();
    let mut rules = RuleEngine::entrance();
    let mut prev_gray: Option<Vec<u8>> = None;
    let mut heatmap = vec![0u32; 32 * 18];
    let mut last_tracks = Vec::new();
    let mut frame_i = 0u64;
    let analyze_every = (8.0 / analyze_fps).round().max(1.0) as u64;
    let started = Instant::now();
    let mut quiet_frames = 0u32;
    let mut last_media_time = 0.0;
    let clip_len = 594.51;

    loop {
        let mut child = match open_source(&source, width, height, live_rtsp) {
            Ok(child) => child,
            Err(err) => {
                mark_stream(&shared, false, &format!("Camera source did not open: {err}"));
                std::thread::sleep(std::time::Duration::from_secs(2));
                continue;
            }
        };
        let mut stdout = child.stdout.take().context("ffmpeg stdout")?;
        let frame_bytes = (width * height * 3) as usize;
        let mut buf = vec![0u8; frame_bytes];
        mark_stream(&shared, true, "");

        loop {
            if stdout.read_exact(&mut buf).is_err() {
                mark_stream(&shared, false, "Camera stream dropped. Retrying.");
                let _ = child.kill();
                break;
            }
            frame_i += 1;
            let media_time = if live_rtsp {
                started.elapsed().as_secs_f64()
            } else {
                (frame_i as f64 / 8.0) % clip_len
            };
            if !live_rtsp && media_time + 1.0 < last_media_time {
                rules = RuleEngine::entrance();
                tracker = Tracker::new();
                last_tracks.clear();
                quiet_frames = 0;
            }
            last_media_time = media_time;
            let motion = motion_score(&buf, prev_gray.as_deref());
            prev_gray = Some(gray(&buf));

            let workflows = shared.lock().unwrap().workflows.clone();
            rules.enabled = workflows.clone();

            let mut infer_ms = 0.0;
            let mut tracks = last_tracks.clone();
            if frame_i % analyze_every == 0 && (motion > 2.5 || frame_i < 16) {
                let t0 = Instant::now();
                let dets = detector.detect(&buf, width, height)?;
                infer_ms = t0.elapsed().as_secs_f32() * 1000.0;
                tracks = tracker.update(&dets);
                last_tracks = tracks.clone();
            }

            let occupancy = tracks.len() as u32;
            let reliable = occupancy < 12;
            for track in &tracks {
                let hx = ((track.bbox.cx() / width as f32) * 32.0) as usize;
                let hy = ((track.bbox.cy() / height as f32) * 18.0) as usize;
                if hx < 32 && hy < 18 {
                    heatmap[hy * 32 + hx] = heatmap[hy * 32 + hx].saturating_add(1);
                }
            }

            let mut fired = rules.evaluate(&tracks, width as f32, height as f32, media_time, occupancy);
            if workflows.get("health").copied().unwrap_or(true) {
                if motion < 0.35 {
                    quiet_frames += 1;
                    if quiet_frames == 160 {
                        fired.push(Fired {
                            kind: "health".into(),
                            title: "Camera looks frozen".into(),
                            detail: "The entrance picture has not changed for 20 seconds.".into(),
                            track_ids: vec![],
                        });
                    }
                } else {
                    quiet_frames = 0;
                }
            }

            let jpeg = encode_jpeg(&buf, width, height, &tracks)?;
            let mut guard = shared.lock().unwrap();
            for item in fired {
                let event = event_from(item, media_time, occupancy);
                let _ = guard.store.insert(&event);
            }
            guard.jpeg = jpeg;
            guard.state.media_time = media_time;
            guard.state.occupancy = occupancy;
            guard.state.tracks_reliable = reliable;
            guard.state.motion = motion;
            if infer_ms > 0.0 {
                guard.state.infer_ms = infer_ms;
            }
            guard.state.analyze_fps = analyze_fps;
            guard.state.tracks = tracks;
            guard.state.zones = rules.zones.clone();
            guard.state.heatmap = heatmap.clone();
            guard.state.detector = detector.name().to_string();
            guard.state.stream_ok = true;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn open_source(source: &str, width: u32, height: u32, live_rtsp: bool) -> Result<std::process::Child> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if live_rtsp {
        cmd.args(["-rtsp_transport", "tcp", "-i", source]);
    } else {
        cmd.args(["-stream_loop", "-1", "-re", "-i", source]);
    }
    cmd.args([
        "-vf",
        &format!("scale={width}:{height},fps=8"),
        "-f",
        "rawvideo",
        "-pix_fmt",
        "bgr24",
        "-",
    ])
    .stdout(Stdio::piped())
    .spawn()
    .context("start ffmpeg")
}

fn mark_stream(shared: &Arc<Mutex<Shared>>, ok: bool, note: &str) {
    let mut guard = shared.lock().unwrap();
    let was_ok = guard.state.stream_ok;
    guard.state.stream_ok = ok;
    if !note.is_empty() {
        guard.state.note = note.to_string();
    }
    if !ok && was_ok && guard.workflows.get("health").copied().unwrap_or(true) {
        let event = event_from(
            Fired {
                kind: "health".into(),
                title: "Camera stream down".into(),
                detail: note.to_string(),
                track_ids: vec![],
            },
            guard.state.media_time,
            guard.state.occupancy,
        );
        let _ = guard.store.insert(&event);
    }
}

fn gray(bgr: &[u8]) -> Vec<u8> {
    bgr.chunks_exact(3)
        .map(|p| ((p[2] as u16 + p[1] as u16 + p[0] as u16) / 3) as u8)
        .collect()
}

fn motion_score(bgr: &[u8], prev: Option<&[u8]>) -> f32 {
    let Some(prev) = prev else { return 99.0 };
    let now = gray(bgr);
    let mut acc = 0u64;
    let mut n = 0u64;
    for (a, b) in now.iter().zip(prev.iter()).step_by(8) {
        acc += a.abs_diff(*b) as u64;
        n += 1;
    }
    if n == 0 { 0.0 } else { acc as f32 / n as f32 }
}

fn encode_jpeg(bgr: &[u8], width: u32, height: u32, tracks: &[crate::types::Track]) -> Result<Vec<u8>> {
    let mut rgb = vec![0u8; bgr.len()];
    for (src, dst) in bgr.chunks_exact(3).zip(rgb.chunks_exact_mut(3)) {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
    }
    for track in tracks {
        draw_box(&mut rgb, width, height, track);
    }
    let img: ImageBuffer<Rgb<u8>, _> =
        ImageBuffer::from_raw(width, height, rgb).context("jpeg buffer")?;
    let mut out = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut out);
    img.write_to(&mut cursor, image::ImageFormat::Jpeg)?;
    Ok(out)
}

fn draw_box(rgb: &mut [u8], width: u32, height: u32, track: &crate::types::Track) {
    let x1 = track.bbox.x1.max(0.0) as u32;
    let y1 = track.bbox.y1.max(0.0) as u32;
    let x2 = (track.bbox.x2 as u32).min(width - 1);
    let y2 = (track.bbox.y2 as u32).min(height - 1);
    for x in x1..=x2 {
        put(rgb, width, height, x, y1);
        put(rgb, width, height, x, y2);
    }
    for y in y1..=y2 {
        put(rgb, width, height, x1, y);
        put(rgb, width, height, x2, y);
    }
}

fn put(rgb: &mut [u8], width: u32, height: u32, x: u32, y: u32) {
    if x >= width || y >= height {
        return;
    }
    let i = ((y * width + x) * 3) as usize;
    rgb[i] = 80;
    rgb[i + 1] = 220;
    rgb[i + 2] = 140;
}
