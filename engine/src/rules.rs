use std::collections::HashMap;

use crate::types::{EventRecord, Track, Zone};

pub struct RuleEngine {
    pub zones: Vec<Zone>,
    cooldown: HashMap<String, f64>,
    dwell: HashMap<(u32, String), f64>,
    prev_side: HashMap<u32, f32>,
    crowd_since: Option<f64>,
    struggle_frames: u32,
    announced: HashMap<(u32, String), bool>,
    seen: HashMap<u32, bool>,
    pub enabled: HashMap<String, bool>,
}

pub struct Fired {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub track_ids: Vec<u32>,
}

impl RuleEngine {
    pub fn entrance() -> Self {
        Self {
            zones: vec![
                Zone {
                    id: "door".into(),
                    name: "Entrance door".into(),
                    x1: 0.00,
                    y1: 0.18,
                    x2: 0.28,
                    y2: 0.78,
                },
                Zone {
                    id: "bench".into(),
                    name: "Waiting bench".into(),
                    x1: 0.00,
                    y1: 0.38,
                    x2: 0.34,
                    y2: 0.68,
                },
                Zone {
                    id: "counter".into(),
                    name: "Host counter".into(),
                    x1: 0.00,
                    y1: 0.62,
                    x2: 0.46,
                    y2: 1.00,
                },
                Zone {
                    id: "floor".into(),
                    name: "Entrance floor".into(),
                    x1: 0.02,
                    y1: 0.22,
                    x2: 0.62,
                    y2: 0.92,
                },
            ],
            cooldown: HashMap::new(),
            dwell: HashMap::new(),
            prev_side: HashMap::new(),
            crowd_since: None,
            struggle_frames: 0,
            announced: HashMap::new(),
            seen: HashMap::new(),
            enabled: default_workflows(),
        }
    }

    pub fn evaluate(
        &mut self,
        tracks: &[Track],
        width: f32,
        height: f32,
        media_time: f64,
        occupancy: u32,
    ) -> Vec<Fired> {
        let mut fired = Vec::new();
        let line_x = 0.24;

        for track in tracks {
            let nx = track.bbox.cx() / width;
            let ny = track.bbox.cy() / height;
            let side = nx - line_x;
            if let Some(prev) = self.prev_side.get(&track.id).copied() {
                if prev < 0.0 && side >= 0.0 && ny > 0.2 && ny < 0.85 {
                    self.maybe(
                        &mut fired,
                        media_time,
                        8.0,
                        "door_in",
                        "Person entered",
                        format!("Track {} crossed in through the entrance door.", track.id),
                        vec![track.id],
                    );
                } else if prev >= 0.0 && side < 0.0 && ny > 0.2 && ny < 0.85 {
                    self.maybe(
                        &mut fired,
                        media_time,
                        8.0,
                        "door_out",
                        "Person left",
                        format!("Track {} crossed out through the entrance door.", track.id),
                        vec![track.id],
                    );
                }
            }
            self.prev_side.insert(track.id, side);

            let zones = self.zones.clone();
            let first_sight = !self.seen.contains_key(&track.id);
            self.seen.insert(track.id, true);
            for zone in zones {
                let key = (track.id, zone.id.clone());
                if zone.contains_norm(nx, ny) {
                    if zone.id == "door" && first_sight {
                        self.maybe(
                            &mut fired,
                            media_time,
                            6.0,
                            "door_in",
                            "Person at the door",
                            format!("Track {} appeared in the entrance doorway.", track.id),
                            vec![track.id],
                        );
                    }
                    let start = *self.dwell.entry(key.clone()).or_insert(media_time);
                    let stayed = media_time - start;
                    let already = self.announced.get(&key).copied().unwrap_or(false);
                    if !already && zone.id == "counter" && stayed >= 2.5 {
                        self.announced.insert(key.clone(), true);
                        self.maybe(
                            &mut fired,
                            media_time,
                            4.0,
                            "counter",
                            "Counter activity",
                            format!("Someone stayed at the host counter for {:.1}s.", stayed),
                            vec![track.id],
                        );
                    }
                    if !already && zone.id == "bench" && stayed >= 4.0 {
                        self.announced.insert(key, true);
                        self.maybe(
                            &mut fired,
                            media_time,
                            4.0,
                            "bench",
                            "Waiting-area dwell",
                            format!("Track {} stayed by the bench for {:.1}s.", track.id, stayed),
                            vec![track.id],
                        );
                    }
                } else {
                    self.dwell.remove(&key);
                    self.announced.remove(&key);
                }
            }
        }

        if self.on("crowd") && occupancy >= 8 {
            let start = *self.crowd_since.get_or_insert(media_time);
            if media_time - start >= 1.5 {
                self.maybe(
                    &mut fired,
                    media_time,
                    20.0,
                    "crowd",
                    "Entrance crowd",
                    format!("{occupancy} people are in view at the entrance."),
                    tracks.iter().map(|t| t.id).collect(),
                );
            }
        } else {
            self.crowd_since = None;
        }

        let mut close_fast = false;
        for (i, a) in tracks.iter().enumerate() {
            for b in tracks.iter().skip(i + 1) {
                let dx = (a.bbox.cx() - b.bbox.cx()) / width;
                let dy = (a.bbox.cy() - b.bbox.cy()) / height;
                let dist = (dx * dx + dy * dy).sqrt();
                let speed = (a.vx.hypot(a.vy) + b.vx.hypot(b.vy)) / width;
                if dist < 0.12 && speed > 0.035 {
                    close_fast = true;
                }
            }
        }
        if close_fast && occupancy < 8 && self.on("altercation") {
            self.struggle_frames += 1;
        } else {
            self.struggle_frames = 0;
        }
        if self.struggle_frames >= 2 {
            self.maybe(
                &mut fired,
                media_time,
                12.0,
                "altercation",
                "Sudden close contact",
                "Two people closed distance quickly. Review the clip before treating this as a fight.".into(),
                tracks.iter().map(|t| t.id).collect(),
            );
            self.struggle_frames = 0;
        }

        fired
    }

    fn maybe(
        &mut self,
        fired: &mut Vec<Fired>,
        now: f64,
        cooldown: f64,
        kind: &str,
        title: &str,
        detail: String,
        track_ids: Vec<u32>,
    ) {
        let workflow = match kind {
            "door_in" | "door_out" => "door",
            other => other,
        };
        if !self.on(workflow) {
            return;
        }
        if let Some(last) = self.cooldown.get(kind) {
            if now - *last < cooldown {
                return;
            }
        }
        self.cooldown.insert(kind.to_string(), now);
        fired.push(Fired {
            kind: kind.to_string(),
            title: title.to_string(),
            detail,
            track_ids,
        });
    }

    fn on(&self, id: &str) -> bool {
        self.enabled.get(id).copied().unwrap_or(true)
    }
}

pub fn default_workflows() -> HashMap<String, bool> {
    ["door", "counter", "bench", "crowd", "altercation", "health"]
        .into_iter()
        .map(|id| (id.to_string(), true))
        .collect()
}

pub fn event_from(fired: Fired, media_time: f64, occupancy: u32) -> EventRecord {
    EventRecord {
        id: uuid::Uuid::new_v4().to_string(),
        kind: fired.kind,
        title: fired.title,
        detail: fired.detail,
        camera: "entrance".into(),
        media_time,
        created_at: chrono::Utc::now().to_rfc3339(),
        occupancy,
        track_ids: fired.track_ids,
        clip_status: "not_requested".into(),
        review: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BBox;

    fn track(id: u32, x: f32) -> Track {
        Track {
            id,
            bbox: BBox {
                x1: x,
                y1: 200.0,
                x2: x + 40.0,
                y2: 360.0,
            },
            score: 0.9,
            age: 0,
            hits: 3,
            vx: 0.0,
            vy: 0.0,
        }
    }

    #[test]
    fn door_cross_fires_once() {
        let mut rules = RuleEngine::entrance();
        let a = rules.evaluate(&[track(1, 80.0)], 960.0, 540.0, 1.0, 1);
        assert!(a.iter().any(|e| e.kind == "door_in"));
        let b = rules.evaluate(&[track(1, 280.0)], 960.0, 540.0, 1.4, 1);
        assert!(b.iter().all(|e| e.kind != "door_in"));
        let c = rules.evaluate(&[track(1, 40.0)], 960.0, 540.0, 12.0, 1);
        assert!(c.iter().any(|e| e.kind == "door_out"));
    }

    #[test]
    fn disabled_counter_stays_quiet() {
        let mut rules = RuleEngine::entrance();
        rules.enabled.insert("counter".into(), false);
        let mut person = track(2, 80.0);
        person.bbox.y1 = 400.0;
        person.bbox.y2 = 520.0;
        rules.evaluate(&[person.clone()], 960.0, 540.0, 1.0, 1);
        let later = rules.evaluate(&[person], 960.0, 540.0, 4.0, 1);
        assert!(later.iter().all(|e| e.kind != "counter"));
    }
}
