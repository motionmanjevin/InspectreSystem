use crate::types::{BBox, Detection, Track};

pub struct Tracker {
    next_id: u32,
    tracks: Vec<Track>,
}

impl Tracker {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            tracks: Vec::new(),
        }
    }

    pub fn update(&mut self, dets: &[Detection]) -> Vec<Track> {
        let mut unmatched: Vec<usize> = (0..dets.len()).collect();
        for track in &mut self.tracks {
            let mut best = None;
            let mut best_iou = 0.3;
            for &i in &unmatched {
                let iou = track.bbox.iou(&dets[i].bbox);
                if iou > best_iou {
                    best_iou = iou;
                    best = Some(i);
                }
            }
            if let Some(i) = best {
                let det = &dets[i];
                track.vx = det.bbox.cx() - track.bbox.cx();
                track.vy = det.bbox.cy() - track.bbox.cy();
                track.bbox = det.bbox.clone();
                track.score = det.score;
                track.hits += 1;
                track.age = 0;
                unmatched.retain(|x| *x != i);
            } else {
                track.age += 1;
                track.bbox = shift(&track.bbox, track.vx, track.vy);
            }
        }
        self.tracks.retain(|t| t.age <= 8);
        for i in unmatched {
            let det = &dets[i];
            self.tracks.push(Track {
                id: self.next_id,
                bbox: det.bbox.clone(),
                score: det.score,
                age: 0,
                hits: 1,
                vx: 0.0,
                vy: 0.0,
            });
            self.next_id += 1;
        }
        self.tracks
            .iter()
            .filter(|t| t.age == 0 && t.hits >= 2)
            .cloned()
            .collect()
    }
}

fn shift(b: &BBox, vx: f32, vy: f32) -> BBox {
    BBox {
        x1: b.x1 + vx,
        y1: b.y1 + vy,
        x2: b.x2 + vx,
        y2: b.y2 + vy,
    }
}
