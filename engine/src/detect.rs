use anyhow::Result;
use ndarray::Array4;
use ort::session::Session;
use ort::value::TensorRef;

use crate::types::{BBox, Detection};

pub struct Detector {
    env: ort::environment::Environment,
    session: Session,
    kind: Kind,
    score: f32,
}

enum Kind {
    Dfine,
    Yolox { size: usize },
}

impl Detector {
    pub fn load(path: &str, kind: &str, score: f32) -> Result<Self> {
        let env = ort::init()
            .with_name("inspectre")
            .build()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let session = Session::builder(&env)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_intra_threads(2)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .commit_from_file(path)
            .map_err(|e| anyhow::anyhow!("load model {path}: {e}"))?;
        let kind = if kind == "dfine" {
            Kind::Dfine
        } else if kind == "yolox-s" {
            Kind::Yolox { size: 640 }
        } else {
            Kind::Yolox { size: 416 }
        };
        Ok(Self {
            env,
            session,
            kind,
            score,
        })
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Dfine => "dfine-s-crowd",
            Kind::Yolox { size: 640 } => "yolox-s",
            Kind::Yolox { .. } => "yolox-tiny",
        }
    }

    pub fn detect(&mut self, bgr: &[u8], width: u32, height: u32) -> Result<Vec<Detection>> {
        match self.kind {
            Kind::Dfine => self.detect_dfine(bgr, width, height),
            Kind::Yolox { size } => self.detect_yolox(bgr, width, height, size),
        }
    }

    fn detect_dfine(&mut self, bgr: &[u8], width: u32, height: u32) -> Result<Vec<Detection>> {
        let mut input = Array4::<f32>::zeros((1, 3, 640, 960));
        for y in 0..640 {
            let fy = (y as f32 + 0.5) * height as f32 / 640.0 - 0.5;
            for x in 0..960 {
                let fx = (x as f32 + 0.5) * width as f32 / 960.0 - 0.5;
                let (b, g, r) = sample_bgr(bgr, width, height, fx, fy);
                input[[0, 0, y, x]] = r / 255.0;
                input[[0, 1, y, x]] = g / 255.0;
                input[[0, 2, y, x]] = b / 255.0;
            }
        }
        let tensor = TensorRef::from_array_view(&input).map_err(|e| anyhow::anyhow!("{e}"))?;
        let outputs = self
            .session
            .run(ort::inputs![tensor])
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let logits = outputs["logits"]
            .try_extract_array::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let boxes = outputs["pred_boxes"]
            .try_extract_array::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut dets = Vec::new();
        for i in 0..300 {
            let logit = logits[[0, i, 0]];
            let score = 1.0 / (1.0 + (-logit).exp());
            if score < self.score {
                continue;
            }
            let cx = boxes[[0, i, 0]];
            let cy = boxes[[0, i, 1]];
            let w = boxes[[0, i, 2]];
            let h = boxes[[0, i, 3]];
            dets.push(Detection {
                bbox: BBox {
                    x1: ((cx - w * 0.5) * width as f32).clamp(0.0, width as f32),
                    y1: ((cy - h * 0.5) * height as f32).clamp(0.0, height as f32),
                    x2: ((cx + w * 0.5) * width as f32).clamp(0.0, width as f32),
                    y2: ((cy + h * 0.5) * height as f32).clamp(0.0, height as f32),
                },
                score,
                label: "person".into(),
            });
        }
        Ok(nms(dets, 0.40))
    }

    fn detect_yolox(
        &mut self,
        bgr: &[u8],
        width: u32,
        height: u32,
        size: usize,
    ) -> Result<Vec<Detection>> {
        let scale = (size as f32 / height as f32).min(size as f32 / width as f32);
        let nw = (width as f32 * scale) as usize;
        let nh = (height as f32 * scale) as usize;
        let mut input = Array4::<f32>::from_elem((1, 3, size, size), 114.0);
        for y in 0..nh {
            let sy = ((y as f32) / scale) as u32;
            let sy = sy.min(height - 1);
            for x in 0..nw {
                let sx = ((x as f32) / scale) as u32;
                let sx = sx.min(width - 1);
                let i = ((sy * width + sx) * 3) as usize;
                input[[0, 0, y, x]] = bgr[i] as f32;
                input[[0, 1, y, x]] = bgr[i + 1] as f32;
                input[[0, 2, y, x]] = bgr[i + 2] as f32;
            }
        }
        let tensor = TensorRef::from_array_view(&input).map_err(|e| anyhow::anyhow!("{e}"))?;
        let outputs = self
            .session
            .run(ort::inputs![tensor])
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let pred = outputs[0]
            .try_extract_array::<f32>()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let rows = pred.shape()[1];
        let mut raw = Vec::with_capacity(rows);
        for r in 0..rows {
            let mut vals = [0f32; 85];
            for c in 0..85 {
                vals[c] = pred[[0, r, c]];
            }
            raw.push(vals);
        }
        let decoded = decode_yolox(&raw, size);
        let mut dets = Vec::new();
        for row in decoded {
            let mut best = 0usize;
            let mut best_s = row[5];
            for c in 6..85 {
                if row[c] > best_s {
                    best_s = row[c];
                    best = c - 5;
                }
            }
            if best != 0 {
                continue;
            }
            let score = row[4] * best_s;
            if score < self.score {
                continue;
            }
            let cx = row[0] / scale;
            let cy = row[1] / scale;
            let w = row[2] / scale;
            let h = row[3] / scale;
            dets.push(Detection {
                bbox: BBox {
                    x1: (cx - w * 0.5).clamp(0.0, width as f32),
                    y1: (cy - h * 0.5).clamp(0.0, height as f32),
                    x2: (cx + w * 0.5).clamp(0.0, width as f32),
                    y2: (cy + h * 0.5).clamp(0.0, height as f32),
                },
                score,
                label: "person".into(),
            });
        }
        let _ = &self.env;
        Ok(nms(dets, 0.45))
    }
}

fn sample_bgr(bgr: &[u8], width: u32, height: u32, x: f32, y: f32) -> (f32, f32, f32) {
    let x = x.clamp(0.0, (width - 1) as f32);
    let y = y.clamp(0.0, (height - 1) as f32);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let dx = x - x0 as f32;
    let dy = y - y0 as f32;
    let pix = |px: u32, py: u32| {
        let i = ((py * width + px) * 3) as usize;
        (bgr[i] as f32, bgr[i + 1] as f32, bgr[i + 2] as f32)
    };
    let (b00, g00, r00) = pix(x0, y0);
    let (b10, g10, r10) = pix(x1, y0);
    let (b01, g01, r01) = pix(x0, y1);
    let (b11, g11, r11) = pix(x1, y1);
    let mix = |a: f32, b: f32, c: f32, d: f32| {
        let top = a + (b - a) * dx;
        let bot = c + (d - c) * dx;
        top + (bot - top) * dy
    };
    (
        mix(b00, b10, b01, b11),
        mix(g00, g10, g01, g11),
        mix(r00, r10, r01, r11),
    )
}

fn decode_yolox(pred: &[[f32; 85]], size: usize) -> Vec<[f32; 85]> {
    let mut out = Vec::with_capacity(pred.len());
    let mut idx = 0;
    for stride in [8usize, 16, 32] {
        let grid = size / stride;
        for gy in 0..grid {
            for gx in 0..grid {
                let mut row = pred[idx];
                row[0] = (row[0] + gx as f32) * stride as f32;
                row[1] = (row[1] + gy as f32) * stride as f32;
                row[2] = row[2].exp() * stride as f32;
                row[3] = row[3].exp() * stride as f32;
                out.push(row);
                idx += 1;
            }
        }
    }
    out
}

pub fn nms(mut dets: Vec<Detection>, thr: f32) -> Vec<Detection> {
    dets.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    let mut keep = Vec::new();
    while let Some(best) = dets.first().cloned() {
        dets.remove(0);
        dets.retain(|d| best.bbox.iou(&d.bbox) < thr);
        keep.push(best);
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BBox;

    #[test]
    fn nms_drops_overlap() {
        let a = Detection {
            bbox: BBox {
                x1: 0.0,
                y1: 0.0,
                x2: 10.0,
                y2: 10.0,
            },
            score: 0.9,
            label: "person".into(),
        };
        let b = Detection {
            bbox: BBox {
                x1: 1.0,
                y1: 1.0,
                x2: 11.0,
                y2: 11.0,
            },
            score: 0.8,
            label: "person".into(),
        };
        assert_eq!(nms(vec![a, b], 0.5).len(), 1);
    }
}
