use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BBox {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl BBox {
    pub fn cx(&self) -> f32 {
        (self.x1 + self.x2) * 0.5
    }
    pub fn cy(&self) -> f32 {
        (self.y1 + self.y2) * 0.5
    }
    pub fn w(&self) -> f32 {
        (self.x2 - self.x1).max(0.0)
    }
    pub fn h(&self) -> f32 {
        (self.y2 - self.y1).max(0.0)
    }
    pub fn area(&self) -> f32 {
        self.w() * self.h()
    }
    pub fn iou(&self, other: &BBox) -> f32 {
        let x1 = self.x1.max(other.x1);
        let y1 = self.y1.max(other.y1);
        let x2 = self.x2.min(other.x2);
        let y2 = self.y2.min(other.y2);
        let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
        let union = self.area() + other.area() - inter;
        if union <= 0.0 { 0.0 } else { inter / union }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x1 && x <= self.x2 && y >= self.y1 && y <= self.y2
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Detection {
    pub bbox: BBox,
    pub score: f32,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Track {
    pub id: u32,
    pub bbox: BBox,
    pub score: f32,
    pub age: u32,
    pub hits: u32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub name: String,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Zone {
    pub fn contains_norm(&self, x: f32, y: f32) -> bool {
        x >= self.x1 && x <= self.x2 && y >= self.y1 && y <= self.y2
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EventRecord {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub camera: String,
    pub media_time: f64,
    pub created_at: String,
    pub occupancy: u32,
    pub track_ids: Vec<u32>,
    pub clip_status: String,
    pub review: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LiveState {
    pub camera: String,
    pub profile: String,
    pub detector: String,
    pub media_time: f64,
    pub occupancy: u32,
    pub tracks_reliable: bool,
    pub motion: f32,
    pub infer_ms: f32,
    pub analyze_fps: f32,
    pub tracks: Vec<Track>,
    pub zones: Vec<Zone>,
    pub heatmap: Vec<u32>,
    pub heat_w: u32,
    pub heat_h: u32,
    pub qwen_ready: bool,
    pub accelerator: String,
    pub note: String,
    pub source: String,
    pub stream_ok: bool,
}
