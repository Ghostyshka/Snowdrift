use crate::config::Config;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrystalKind {
    SoftPuff,
    Dendrite,
    StarPlate,
    FernStar,
}

impl CrystalKind {
    fn pick_for_radius(radius: f32) -> Self {
        if radius < 1.6 {
            Self::SoftPuff
        } else {
            match fastrand::u8(0..9) {
                0..=3 => Self::Dendrite,
                4..=6 => Self::StarPlate,
                _ => Self::FernStar,
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Flake {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub phase: f32,
    pub amplitude: f32,
    pub alpha: f32,
    pub angle: f32,
    pub spin: f32,
    pub kind: CrystalKind,
    pub shed: bool,
}

impl Flake {
    pub fn spawn_ambient(width: f32, height: f32, cfg: &Config, random_y: bool) -> Self {
        let radius = rand_range(cfg.min_radius, cfg.max_radius);
        let y = if random_y {
            rand_range(0.0, height.max(1.0))
        } else {
            rand_range(-32.0, -3.0)
        };
        let spin_mag = rand_range(0.35, 1.45);
        let spin = if fastrand::bool() {
            spin_mag
        } else {
            -spin_mag
        };

        Self {
            x: rand_range(0.0, width.max(1.0)),
            y,
            vx: 0.0,
            vy: 26.0 + radius * 18.0,
            radius,
            phase: rand_range(0.0, TAU),
            amplitude: rand_range(12.0, 38.0),
            alpha: rand_range(0.48, 0.96),
            angle: rand_range(0.0, TAU),
            spin,
            kind: CrystalKind::pick_for_radius(radius),
            shed: false,
        }
    }

    pub fn spawn_shed(x: f32, y: f32, impulse_vx: f32, impulse_vy: f32, cfg: &Config) -> Self {
        let radius = rand_range(
            cfg.min_radius.min(2.6),
            ((cfg.min_radius + cfg.max_radius) * 0.45).max(2.8),
        );
        Self {
            x,
            y,
            vx: impulse_vx + rand_range(-42.0, 42.0),
            vy: (35.0 + impulse_vy).max(-75.0) + rand_range(-15.0, 35.0),
            radius,
            phase: rand_range(0.0, TAU),
            amplitude: rand_range(6.0, 18.0),
            alpha: rand_range(0.65, 0.98),
            angle: rand_range(0.0, TAU),
            spin: rand_range(-2.4, 2.4),
            kind: CrystalKind::Dendrite,
            shed: true,
        }
    }
}

pub fn rand_range(min: f32, max: f32) -> f32 {
    if (max - min).abs() <= f32::EPSILON {
        return min;
    }
    min + (max - min) * fastrand::f32()
}
