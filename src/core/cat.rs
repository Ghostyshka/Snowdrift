use crate::config::Config;
use crate::core::accumulation::{BIN_WIDTH, HeightMap};
use crate::core::flake::{Flake, rand_range};
use std::f32::consts::TAU;

const CAT_BASE_SPEED: f32 = 124.0;
const CAT_MARGIN: f32 = 110.0;
const MIN_SNOWBALL_RADIUS: f32 = 6.5;
const MAX_SNOWBALL_RADIUS: f32 = 44.0;

#[derive(Debug, Clone, Copy)]
pub struct ActiveCat {
    pub x: f32,
    pub dir: f32,
    pub phase: f32,
    pub paw_push_phase: f32,
    pub snowball_x: f32,
    pub snowball_radius: f32,
    pub snowball_angle: f32,
    snowball_area: f32,
}

#[derive(Debug, Default)]
pub struct SnowCat {
    active: Option<ActiveCat>,
    next_from_left: bool,
}

impl SnowCat {
    pub fn new() -> Self {
        Self {
            active: None,
            next_from_left: true,
        }
    }

    pub fn active(&self) -> Option<ActiveCat> {
        self.active
    }

    pub fn summon(&mut self, screen_width: f32) {
        if self.active.is_some() || screen_width < 40.0 {
            return;
        }
        let from_left = self.next_from_left;
        self.next_from_left = !self.next_from_left;

        let (x, dir) = if from_left {
            (-CAT_MARGIN, 1.0)
        } else {
            (screen_width + CAT_MARGIN, -1.0)
        };

        let r0 = MIN_SNOWBALL_RADIUS;
        self.active = Some(ActiveCat {
            x,
            dir,
            phase: 0.0,
            paw_push_phase: 0.0,
            snowball_x: x + dir * (28.0 + r0),
            snowball_radius: r0,
            snowball_angle: 0.0,
            snowball_area: std::f32::consts::PI * r0 * r0,
        });
    }

    pub fn reset(&mut self) {
        self.active = None;
    }

    pub fn step(
        &mut self,
        dt: f32,
        screen_width: f32,
        ground_y: f32,
        ground: &mut HeightMap,
        cfg: &Config,
        shed_out: &mut Vec<Flake>,
    ) {
        if self.active.is_none() && cfg.accumulation_enabled && cfg.cat_cleaner_enabled {
            let threshold = (cfg.max_drift_height * 0.5).max(8.0);
            let peak = ground.peak_height();
            let avg = ground.average_height();
            if peak >= threshold && avg >= threshold * 0.32 {
                self.summon(screen_width);
            }
        }

        let Some(mut cat) = self.active else {
            return;
        };

        let load_slowdown =
            1.0 - ((cat.snowball_radius - MIN_SNOWBALL_RADIUS) / 95.0).clamp(0.0, 0.32);
        let speed = CAT_BASE_SPEED * load_slowdown;
        let dx = cat.dir * speed * dt;

        let prev_ball_x = cat.snowball_x;
        cat.x += dx;
        cat.phase += dt * 9.2 * load_slowdown;
        cat.paw_push_phase += dt * 13.5 * load_slowdown;

        cat.snowball_x = cat.x + cat.dir * (30.5 + cat.snowball_radius);
        let contact_half = (cat.snowball_radius * 0.72).max(10.0);
        let sweep_min = prev_ball_x.min(cat.snowball_x) - contact_half;
        let sweep_max = prev_ball_x.max(cat.snowball_x) + contact_half;

        let cleared_bins_sum = ground.sweep_range(sweep_min, sweep_max);
        if cleared_bins_sum > 0.1 {
            let added_area = cleared_bins_sum * BIN_WIDTH * 0.16;
            cat.snowball_area += added_area;
            cat.snowball_radius = (cat.snowball_area / std::f32::consts::PI)
                .sqrt()
                .clamp(MIN_SNOWBALL_RADIUS, MAX_SNOWBALL_RADIUS);
            cat.snowball_x = cat.x + cat.dir * (30.5 + cat.snowball_radius);
        }

        let angular_delta = dx / cat.snowball_radius.max(4.0);
        cat.snowball_angle = (cat.snowball_angle + angular_delta).rem_euclid(TAU);

        if cleared_bins_sum > 10.0 && shed_out.len() < 650 && fastrand::f32() < 0.75 {
            let front_x = cat.snowball_x + cat.dir * (cat.snowball_radius * 0.85);
            if front_x >= 0.0 && front_x <= screen_width {
                let py = (ground_y - rand_range(3.0, cat.snowball_radius.min(22.0))).max(0.0);
                let spray_vx = cat.dir * rand_range(45.0, 115.0);
                let spray_vy = -rand_range(55.0, 120.0);
                let mut puff = Flake::spawn_shed(front_x, py, spray_vx, spray_vy, cfg);
                puff.radius = rand_range(1.1, 2.2);
                puff.alpha = rand_range(0.5, 0.85);
                shed_out.push(puff);
            }
        }

        let exit_limit = CAT_MARGIN + cat.snowball_radius * 2.0;
        let finished = (cat.dir > 0.0 && cat.x > screen_width + exit_limit)
            || (cat.dir < 0.0 && cat.x < -exit_limit);

        self.active = if finished { None } else { Some(cat) };
    }
}
