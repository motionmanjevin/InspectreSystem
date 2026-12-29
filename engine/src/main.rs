mod detect;
mod nvr;
mod pipeline;
mod qwen;
mod rules;
mod store;
mod track;
mod types;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use tower_http::cors::CorsLayer;

use pipeline::Shared;
use types::LiveState;

#[derive(Clone)]
struct AppState {
    shared: Arc<Mutex<Shared>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let root = find_root();
    load_dotenv(&root);
    let profile = std::env::var("INSPECTRE_PROFILE").unwrap_or_else(|_| "dev".into());
    let (kind, model_name, score, fps, note) = profile_settings(&profile);
    let (kind, model_name, score) = detector_override(kind, model_name, score);
    let model = root.join("models").join(model_name);
    let archive = root.join("media").join("entrance.mp4");
    let source = std::env::var("INSPECTRE_SOURCE").unwrap_or_else(|_| archive.display().to_string());
    if !model.exists() {
        anyhow::bail!(
            "missing model {}. Run scripts/fetch-models.sh from the repository root.",
            model.display()
        );
    }
    if !source.starts_with("rtsp://") && !PathBuf::from(&source).exists() {
        anyhow::bail!(
            "missing camera source {source}. Copy the sample clip to media/entrance.mp4, or set INSPECTRE_SOURCE to an rtsp:// camera."
        );
    }
    std::fs::create_dir_all(root.join("data/clips"))?;
    let store = store::Store::open(root.join("data/inspectre.db").to_str().unwrap())?;
    let workflows = store.workflows()?;
    let state = LiveState {
        camera: "Entrance".into(),
        profile: profile.clone(),
        detector: kind.into(),
        media_time: 0.0,
        occupancy: 0,
        tracks_reliable: true,
        motion: 0.0,
        infer_ms: 0.0,
        analyze_fps: fps,
        tracks: vec![],
        zones: rules::RuleEngine::entrance().zones,
        heatmap: vec![0; 32 * 18],
        heat_w: 32,
        heat_h: 18,
        qwen_ready: qwen::configured(),
        accelerator: if profile == "pi5-hailo" {
            "absent".into()
        } else {
            "cpu".into()
        },
        note: note.into(),
        source: if source.starts_with("rtsp://") {
            "rtsp".into()
        } else {
            "sample-nvr".into()
        },
        stream_ok: false,
    };
    let shared = Arc::new(Mutex::new(Shared {
        state,
        jpeg: Vec::new(),
        store,
        archive,
        clips: root.join("data/clips"),
        workflows,
    }));
    pipeline::start(
        shared.clone(),
        model,
        kind.into(),
        score,
        fps,
        source,
        if profile.starts_with("pi5") { 960 } else { 1280 },
        if profile.starts_with("pi5") { 540 } else { 720 },
    );

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/state", get(live))
        .route("/api/frame.jpg", get(frame))
        .route("/api/events", get(events))
        .route("/api/events/{id}/clip", post(request_clip))
        .route("/api/events/{id}/clip.mp4", get(get_clip))
        .route("/api/events/{id}/review", post(review))
        .route("/api/workflows", get(list_workflows))
        .route("/api/workflows/{id}", post(set_workflow))
        .layer(
            CorsLayer::new()
                .allow_origin([
                    "http://127.0.0.1:18766".parse().unwrap(),
                    "http://localhost:18766".parse().unwrap(),
                ])
                .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
                .allow_headers([header::CONTENT_TYPE]),
        )
        .with_state(AppState { shared });

    let addr = SocketAddr::from(([127, 0, 0, 1], 18765));
    tracing::info!("inspectre engine on http://{addr}");
    tracing::info!("open the console at http://127.0.0.1:18766");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

fn find_root() -> PathBuf {
    if let Ok(root) = std::env::var("INSPECTRE_ROOT") {
        if !root.trim().is_empty() && root != "." {
            return PathBuf::from(root);
        }
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("models").is_dir() && dir.join("engine").is_dir() {
            return dir;
        }
        if !dir.pop() {
            return PathBuf::from(".");
        }
    }
}

fn load_dotenv(root: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(root.join(".env")) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || std::env::var_os(key).is_some() {
            continue;
        }
        let value = value.trim().trim_matches('"').trim_matches('\'');
        // Startup only, before the pipeline thread reads the environment.
        unsafe { std::env::set_var(key, value) };
    }
}

fn detector_override<'a>(
    kind: &'a str,
    model_name: &'a str,
    score: f32,
) -> (&'a str, &'a str, f32) {
    match std::env::var("INSPECTRE_DETECTOR").ok().as_deref() {
        Some("yolox") => ("yolox", "yolox_tiny.onnx", 0.35),
        Some("yolox-s") => ("yolox-s", "yolox_s.onnx", 0.35),
        _ => (kind, model_name, score),
    }
}

fn profile_settings(profile: &str) -> (&'static str, &'static str, f32, f32, &'static str) {
    match profile {
        "pi5-cpu" | "pi5-4g" | "pi5-8g" => (
            "dfine",
            "dfine_crowd.onnx",
            0.53,
            1.0,
            "Pi CPU profile: D-FINE at 1 analyzed frame per second. YOLOX-tiny missed the overhead counter view on this camera.",
        ),
        "pi5-hailo" => (
            "dfine",
            "dfine_crowd.onnx",
            0.53,
            1.0,
            "Hailo runtime is not present, so this profile stays on the CPU path.",
        ),
        "mini-pc" => (
            "dfine",
            "dfine_crowd.onnx",
            0.53,
            2.0,
            "Mini PC profile: D-FINE crowd detector at 2 analyzed frames per second.",
        ),
        _ => (
            "dfine",
            "dfine_crowd.onnx",
            0.53,
            4.0,
            "Dev profile: D-FINE crowd detector. Footage stays on the sample NVR.",
        ),
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"ok": true}))
}

async fn live(State(app): State<AppState>) -> Json<LiveState> {
    Json(app.shared.lock().unwrap().state.clone())
}

async fn frame(State(app): State<AppState>) -> Response {
    let jpeg = app.shared.lock().unwrap().jpeg.clone();
    if jpeg.is_empty() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    Response::builder()
        .header(header::CONTENT_TYPE, "image/jpeg")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(jpeg))
        .unwrap()
}

async fn events(State(app): State<AppState>) -> impl IntoResponse {
    match app.shared.lock().unwrap().store.list() {
        Ok(list) => Json(list).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

fn refuse_cross_site(headers: &HeaderMap) -> bool {
    match headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        Some(site) if site != "same-origin" && site != "none" => true,
        _ => false,
    }
}

async fn request_clip(
    State(app): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if refuse_cross_site(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !valid_event_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let (event, archive, clips) = {
        let guard = app.shared.lock().unwrap();
        let event = match guard.store.get(&id) {
            Ok(Some(event)) => event,
            Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
        };
        (event, guard.archive.clone(), guard.clips.clone())
    };
    let start = (event.media_time - 4.0).max(0.0);
    let end = event.media_time + 6.0;
    let out = clips.join(format!("{id}.mp4"));
    let clipped = if let Ok(template) = std::env::var("INSPECTRE_NVR_TEMPLATE") {
        if template.trim().is_empty() {
            nvr::clip_window(&archive, start, end, &out)
        } else {
            nvr::clip_from_template(template.trim(), start, end, &out)
        }
    } else if archive.exists() {
        nvr::clip_window(&archive, start, end, &out)
    } else {
        Err(anyhow::anyhow!("no recorder archive is configured"))
    };
    match clipped {
        Ok(_) => {
            let _ = app.shared.lock().unwrap().store.set_clip(&id, "ready");
            Json(serde_json::json!({"status": "ready", "start": start, "end": end})).into_response()
        }
        Err(err) => {
            let _ = app.shared.lock().unwrap().store.set_clip(&id, "missing");
            (StatusCode::BAD_GATEWAY, err.to_string()).into_response()
        }
    }
}

async fn get_clip(State(app): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    if !valid_event_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = app.shared.lock().unwrap().clips.join(format!("{id}.mp4"));
    match std::fs::read(&path) {
        Ok(bytes) => Response::builder()
            .header(header::CONTENT_TYPE, "video/mp4")
            .body(Body::from(bytes))
            .unwrap()
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct ReviewBody {
    question: Option<String>,
}

async fn review(
    State(app): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ReviewBody>,
) -> impl IntoResponse {
    if refuse_cross_site(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !valid_event_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if !qwen::configured() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Qwen is not configured on this appliance.",
        )
            .into_response();
    }
    let (event, media) = {
        let guard = app.shared.lock().unwrap();
        match guard.store.get(&id) {
            Ok(Some(event)) => (event, guard.archive.clone()),
            Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
        }
    };
    let dir = std::env::temp_dir().join(format!("inspectre-{id}"));
    let start = (event.media_time - 2.0).max(0.0);
    let frames = match nvr::still_frames(&media, start, 4, &dir) {
        Ok(frames) if !frames.is_empty() => frames,
        _ => {
            return (StatusCode::BAD_GATEWAY, "Could not read the event window.").into_response();
        }
    };
    let question = body.question.unwrap_or_else(|| {
        "Describe what is happening in these entrance-camera frames in plain sentences. Note people, movement, and anything an operator should check. Do not identify anyone by name. Do not use markdown, headings, or bullet symbols.".into()
    });
    let prompt = format!(
        "Camera Entrance. Local rule: {}. Local detail: {}. Occupancy estimate: {}. Operator question: {}",
        event.title, event.detail, event.occupancy, question
    );
    let prompt = format!("{prompt} Answer in English, in plain sentences. Do not use markdown.");
    match qwen::review_frames(&frames, &prompt).await {
        Ok(text) => {
            let _ = app.shared.lock().unwrap().store.set_review(&id, &text);
            Json(serde_json::json!({"review": text})).into_response()
        }
        Err(err) => (StatusCode::BAD_GATEWAY, err.to_string()).into_response(),
    }
}

async fn list_workflows(State(app): State<AppState>) -> impl IntoResponse {
    let guard = app.shared.lock().unwrap();
    Json(workflow_list(&guard.workflows)).into_response()
}

#[derive(Deserialize)]
struct WorkflowBody {
    enabled: bool,
}

async fn set_workflow(
    State(app): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<WorkflowBody>,
) -> impl IntoResponse {
    if refuse_cross_site(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut guard = app.shared.lock().unwrap();
    if !guard.workflows.contains_key(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Err(err) = guard.store.set_workflow(&id, body.enabled) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    guard.workflows.insert(id, body.enabled);
    Json(workflow_list(&guard.workflows)).into_response()
}

fn workflow_list(enabled: &std::collections::HashMap<String, bool>) -> Vec<serde_json::Value> {
    [
        ("door", "Door crossing", "In and out at the entrance."),
        ("counter", "Host counter", "Someone stays at the counter."),
        ("bench", "Waiting bench", "Dwell in the waiting area."),
        ("crowd", "Crowd", "Eight or more people held in view."),
        ("altercation", "Close contact", "Two people close distance quickly."),
        ("health", "Camera health", "Frozen picture or a dropped stream."),
    ]
    .into_iter()
    .map(|(id, title, detail)| {
        serde_json::json!({
            "id": id,
            "title": title,
            "detail": detail,
            "enabled": enabled.get(id).copied().unwrap_or(true),
        })
    })
    .collect()
}

fn valid_event_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok()
}
