use crate::config::Config;
use crate::core::accumulation::AccumulationState;
use crate::core::cat::{ActiveCat, SnowCat};
use crate::core::collider::WindowCollider;
use crate::core::flake::Flake;

const MAX_SHED_FLAKES: usize = 700;

pub struct Simulation {
    width: i32,
    height: i32,
    elapsed: f32,
    ambient_flakes: Vec<Flake>,
    shed_flakes: Vec<Flake>,
    cat: SnowCat,
    pub accumulation: AccumulationState,
}

impl Simulation {
    pub fn new(width: i32, height: i32, cfg: &Config) -> Self {
        let mut ambient_flakes = Vec::with_capacity(cfg.flake_count);
        for _ in 0..cfg.flake_count {
            ambient_flakes.push(Flake::spawn_ambient(width as f32, height as f32, cfg, true));
        }
        Self {
            width,
            height,
            elapsed: 0.0,
            ambient_flakes,
            shed_flakes: Vec::new(),
            cat: SnowCat::new(),
            accumulation: AccumulationState::new(width, cfg.max_drift_height),
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn active_cat(&self) -> Option<ActiveCat> {
        self.cat.active()
    }

    pub fn summon_cat(&mut self) {
        self.cat.summon(self.width as f32);
    }

    pub fn resize(&mut self, width: i32, height: i32, cfg: &Config) {
        if width <= 0 || height <= 0 {
            return;
        }
        self.width = width;
        self.height = height;
        self.accumulation.resize_screen(width, cfg.max_drift_height);
    }

    pub fn clear_snow(&mut self) {
        self.accumulation.clear();
        self.shed_flakes.clear();
        self.cat.reset();
    }

    pub fn sync_windows(&mut self, windows: &[WindowCollider], cfg: &Config) {
        self.accumulation
            .sync_windows(windows, cfg, &mut self.shed_flakes);
        self.trim_shed_flakes();
    }

    pub fn flakes(&self) -> impl Iterator<Item = &Flake> {
        self.ambient_flakes.iter().chain(self.shed_flakes.iter())
    }

    pub fn step(&mut self, dt: f32, cfg: &Config) {
        let dt = dt.clamp(0.001, 0.1);
        self.elapsed += dt;
        self.accumulation
            .resize_screen(self.width, cfg.max_drift_height);
        self.reconcile_flake_count(cfg);

        let w = self.width as f32;
        let h = self.height as f32;
        let ground_y = (h - cfg.bottom_offset).max(0.0);
        let gust = (self.elapsed * 0.45).sin() * 18.0 * cfg.wind_strength.abs();
        let wind_px = cfg.wind_strength * 65.0 + gust;

        self.cat.step(
            dt,
            w,
            ground_y,
            &mut self.accumulation.ground,
            cfg,
            &mut self.shed_flakes,
        );

        for i in 0..self.ambient_flakes.len() {
            let prev_y = self.ambient_flakes[i].y;
            Self::advance_flake(&mut self.ambient_flakes[i], self.elapsed, dt, wind_px, cfg);
            Self::wrap_horizontal(&mut self.ambient_flakes[i], w);

            let collided = self.accumulation.try_collide_and_deposit(
                prev_y,
                &self.ambient_flakes[i],
                h,
                cfg,
                &mut self.shed_flakes,
            );
            if collided || self.ambient_flakes[i].y > h + 18.0 {
                self.ambient_flakes[i] = Flake::spawn_ambient(w, h, cfg, false);
            }
        }

        let mut idx = 0;
        let mut newly_spilled = Vec::new();
        while idx < self.shed_flakes.len() {
            let prev_y = self.shed_flakes[idx].y;
            self.shed_flakes[idx].vy += 260.0 * dt;
            self.shed_flakes[idx].vx *= (1.0 - 2.4 * dt).max(0.0);
            Self::advance_flake(
                &mut self.shed_flakes[idx],
                self.elapsed,
                dt,
                wind_px * 0.5,
                cfg,
            );

            let out_of_bounds = self.shed_flakes[idx].y > h + 20.0
                || self.shed_flakes[idx].x < -30.0
                || self.shed_flakes[idx].x > w + 30.0;
            let collided = !out_of_bounds
                && self.shed_flakes[idx].vy > 0.0
                && self.accumulation.try_collide_and_deposit(
                    prev_y,
                    &self.shed_flakes[idx],
                    h,
                    cfg,
                    &mut newly_spilled,
                );

            if out_of_bounds || collided {
                self.shed_flakes.swap_remove(idx);
            } else {
                idx += 1;
            }
        }
        self.shed_flakes.extend(newly_spilled);

        if cfg.accumulation_enabled {
            self.accumulation
                .step_smoothing(dt, cfg, &mut self.shed_flakes);
        }
        self.trim_shed_flakes();
    }

    fn trim_shed_flakes(&mut self) {
        if self.shed_flakes.len() > MAX_SHED_FLAKES {
            let overflow = self.shed_flakes.len() - MAX_SHED_FLAKES;
            self.shed_flakes.drain(0..overflow);
        }
    }

    fn advance_flake(flake: &mut Flake, elapsed: f32, dt: f32, wind_px: f32, cfg: &Config) {
        let sway = (elapsed * 1.6 + flake.phase).sin() * flake.amplitude;
        let speed_scale = if flake.shed { 1.0 } else { cfg.fall_speed };
        flake.y += flake.vy * speed_scale * dt;
        flake.x += (flake.vx + wind_px + sway) * dt;
        flake.angle = (flake.angle + flake.spin * dt).rem_euclid(std::f32::consts::TAU);
    }

    fn wrap_horizontal(flake: &mut Flake, width: f32) {
        if flake.x < -16.0 {
            flake.x = width + 10.0;
        } else if flake.x > width + 16.0 {
            flake.x = -10.0;
        }
    }

    fn reconcile_flake_count(&mut self, cfg: &Config) {
        let target = cfg.flake_count;
        if self.ambient_flakes.len() > target {
            self.ambient_flakes.truncate(target);
        } else {
            while self.ambient_flakes.len() < target {
                self.ambient_flakes.push(Flake::spawn_ambient(
                    self.width as f32,
                    self.height as f32,
                    cfg,
                    true,
                ));
            }
        }

        for flake in &mut self.ambient_flakes {
            if flake.radius < cfg.min_radius || flake.radius > cfg.max_radius {
                flake.radius = flake.radius.clamp(cfg.min_radius, cfg.max_radius);
                flake.vy = 26.0 + flake.radius * 18.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::flake::CrystalKind;

    #[test]
    fn ground_accumulates_when_flakes_reach_bottom() {
        let cfg = Config {
            flake_count: 40,
            fall_speed: 4.0,
            cat_cleaner_enabled: false,
            ..Config::default()
        };
        let mut sim = Simulation::new(400, 200, &cfg);

        for _ in 0..120 {
            sim.step(0.05, &cfg);
        }

        assert!(sim.accumulation.ground.has_snow());
    }

    #[test]
    fn cat_rolls_growing_snowball_and_clears_drift() {
        let cfg = Config {
            flake_count: 10,
            max_drift_height: 40.0,
            cat_cleaner_enabled: true,
            ..Config::default()
        };
        let mut sim = Simulation::new(220, 200, &cfg);

        for x in (0..220).step_by(2) {
            for _ in 0..18 {
                let _ = sim.accumulation.ground.deposit(x as f32, 4.0);
            }
        }
        assert!(sim.accumulation.ground.peak_height() >= 20.0);

        sim.step(0.05, &cfg);
        let initial_radius = sim.active_cat().expect("cat spawned").snowball_radius;

        for _ in 0..25 {
            sim.step(0.05, &cfg);
        }
        let grown_radius = sim.active_cat().expect("cat still rolling").snowball_radius;
        assert!(grown_radius > initial_radius + 4.0);

        for _ in 0..90 {
            sim.step(0.05, &cfg);
        }
        assert!(sim.accumulation.ground.average_height() < 5.0);
    }

    #[test]
    fn window_shelf_tapers_to_zero_at_edges_and_sheds_on_move() {
        let cfg = Config::default();
        let mut sim = Simulation::new(600, 400, &cfg);
        let win = WindowCollider {
            id: 42,
            x: 100,
            y: 200,
            width: 240,
            height: 150,
        };
        sim.sync_windows(&[win], &cfg);

        let mut spilled = Vec::new();
        for _ in 0..20 {
            for x in (112..328).step_by(4) {
                let flake = Flake {
                    x: x as f32,
                    y: 201.0,
                    vx: 0.0,
                    vy: 60.0,
                    radius: 4.5,
                    phase: 0.0,
                    amplitude: 0.0,
                    alpha: 1.0,
                    angle: 0.0,
                    spin: 0.0,
                    kind: CrystalKind::Dendrite,
                    shed: false,
                };
                let _ = sim.accumulation.try_collide_and_deposit(
                    192.0,
                    &flake,
                    400.0,
                    &cfg,
                    &mut spilled,
                );
            }
        }

        let shelf = sim
            .accumulation
            .shelves_iter()
            .next()
            .expect("shelf exists");
        let bins = shelf.map.bins();
        assert!(bins[0] < 1.0);
        assert!(bins[bins.len() - 1] < 1.0);
        assert!(shelf.map.peak_height() > 8.0);

        let moved = WindowCollider {
            x: 260,
            y: 250,
            ..win
        };
        sim.sync_windows(&[moved], &cfg);

        assert!(!sim.shed_flakes.is_empty());
    }
}
