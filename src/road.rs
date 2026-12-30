//! Geometria pseudo-3D con dossi e avvallamenti veri (curvatura verticale k).
use crate::levels::Level;

pub const CAM_H: f32 = 2.3;
pub const PLAYER_Z: f32 = 7.0;
pub const PLAYER_W: f32 = 2.3; // larghezza dello sprite in metri
pub const RAIL_OFFSET: f32 = 0.9; // distanza del guardrail dal bordo strada

pub fn curve_at(l: &Level, s: f32) -> f32 {
    let t = l.progress();
    let p = s * l.twist * (1.0 + 0.45 * t) + (l.seed % 1500) as f32;
    // la terza armonica aggiunge sequenze a S sempre piu' marcate
    let c = (p / 230.0).sin() + 0.5 * (p / 97.0).sin() + 0.55 * t * (p / 55.0).sin();
    (c * l.curve * 0.67 * (s / 120.0).clamp(0.0, 1.0)).clamp(-2.2, 2.2)
}

pub fn hill_at(l: &Level, s: f32) -> f32 {
    let p = s + (l.seed % 900) as f32;
    ((p / 190.0).sin() + 0.4 * (p / 83.0).sin()) * l.hill * (s / 150.0).clamp(0.0, 1.0)
}

pub struct View {
    pub f: f32,
    pub cx: f32,
    pub horizon: f32,
    pub bend: f32,
    pub k: f32,
    pub cam_x: f32,
}

impl View {
    pub fn new(w: usize, y0: i32, h: i32, l: &Level, pos: f32, cam_x: f32) -> Self {
        let (w, h) = (w as f32, h as f32);
        View {
            f: (w * 0.8).min(h * 1.45),
            cx: w * 0.5,
            horizon: y0 as f32 + h * 0.45,
            bend: curve_at(l, pos + 40.0) * 0.002,
            k: hill_at(l, pos + 50.0) * 0.00016,
            cam_x,
        }
    }

    /// (x schermo, y schermo, pixel per metro)
    pub fn project(&self, z: f32, x: f32) -> (f32, f32, f32) {
        let s = self.f / z;
        let b = z.min(250.0);
        (self.cx + (x - self.cam_x + self.bend * b * b) * s, self.horizon + (CAM_H - self.k * b * b) * s, s)
    }

    /// Distanza della strada sulla riga y, se visibile.
    pub fn depth(&self, y: f32) -> Option<f32> {
        let d = (y - self.horizon) / self.f;
        let disc = d * d + 4.0 * self.k * CAM_H;
        if disc < 0.0 || d + disc.sqrt() <= 1e-5 {
            return None;
        }
        Some(2.0 * CAM_H / (d + disc.sqrt())).filter(|z| *z < 400.0)
    }
}
