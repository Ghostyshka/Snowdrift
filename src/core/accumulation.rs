use crate::config::Config;
use crate::core::collider::WindowCollider;
use crate::core::flake::{Flake, rand_range};
use std::collections::HashMap;

pub const BIN_WIDTH: f32 = 2.0;
const GROUND_SLOPE_DELTA: f32 = 1.05;
const SHELF_SLOPE_DELTA: f32 = 0.72;
const NATURAL_DECAY_PER_SEC: f32 = 0.08;

#[derive(Debug, Default, Clone, Copy)]
pub struct EdgeOverflow {
    pub left: f32,
    pub right: f32,
}

#[derive(Debug, Clone)]
pub struct HeightMap {
    bins: Vec<f32>,
    max_height: f32,
    open_edges: bool,
    max_slope_delta: f32,
}

impl HeightMap {
    pub fn new(pixel_width: i32, max_height: f32) -> Self {
        Self::with_mode(pixel_width, max_height, false)
    }

    pub fn new_open_ledge(pixel_width: i32, max_height: f32) -> Self {
        Self::with_mode(pixel_width, max_height, true)
    }

    fn with_mode(pixel_width: i32, max_height: f32, open_edges: bool) -> Self {
        let count = ((pixel_width.max(2) as f32) / BIN_WIDTH).ceil() as usize;
        let max_slope_delta = if open_edges {
            SHELF_SLOPE_DELTA
        } else {
            GROUND_SLOPE_DELTA
        };
        Self {
            bins: vec![0.0; count.max(2)],
            max_height,
            open_edges,
            max_slope_delta,
        }
    }

    pub fn set_max_height(&mut self, max_height: f32) {
        self.max_height = max_height;
        for idx in 0..self.bins.len() {
            let cap = self.local_cap(idx);
            if self.bins[idx] > cap {
                self.bins[idx] = cap;
            }
        }
    }

    pub fn resize(&mut self, pixel_width: i32) {
        let count = (((pixel_width.max(2) as f32) / BIN_WIDTH).ceil() as usize).max(2);
        if self.bins.len() != count {
            self.bins.resize(count, 0.0);
        }
    }

    pub fn clear(&mut self) {
        self.bins.fill(0.0);
    }

    pub fn bins(&self) -> &[f32] {
        &self.bins
    }

    pub fn has_snow(&self) -> bool {
        self.bins.iter().any(|&h| h > 0.35)
    }

    pub fn peak_height(&self) -> f32 {
        self.bins.iter().copied().fold(0.0_f32, f32::max)
    }

    pub fn average_height(&self) -> f32 {
        if self.bins.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.bins.iter().sum();
        sum / (self.bins.len() as f32)
    }

    pub fn sweep_range(&mut self, min_x: f32, max_x: f32) -> f32 {
        if self.bins.is_empty() || max_x <= min_x {
            return 0.0;
        }
        let start = ((min_x / BIN_WIDTH).floor() as isize).max(0) as usize;
        let end = ((max_x / BIN_WIDTH).ceil() as isize).clamp(0, self.bins.len() as isize) as usize;
        if start >= end {
            return 0.0;
        }

        let mut cleared_volume = 0.0_f32;
        for cell in &mut self.bins[start..end] {
            if *cell > 0.25 {
                cleared_volume += *cell;
                *cell = 0.0;
            }
        }
        cleared_volume
    }

    pub fn height_at(&self, local_x: f32) -> f32 {
        if self.bins.is_empty() || local_x < 0.0 {
            return 0.0;
        }
        let pos = local_x / BIN_WIDTH;
        let idx = pos.floor() as usize;
        if idx >= self.bins.len() {
            return 0.0;
        }
        let frac = pos - idx as f32;
        let h0 = self.bins[idx];
        let h1 = self
            .bins
            .get(idx + 1)
            .copied()
            .unwrap_or(if self.open_edges { 0.0 } else { h0 });
        h0 + (h1 - h0) * frac
    }

    pub fn deposit(&mut self, local_x: f32, radius: f32) -> EdgeOverflow {
        if self.bins.is_empty() || local_x < 0.0 {
            return EdgeOverflow::default();
        }
        let center = (local_x / BIN_WIDTH).round() as isize;
        let spread = ((radius * 1.65) / BIN_WIDTH).ceil() as isize + 1;
        let volume = (radius * 0.48).clamp(0.35, 2.8);

        for offset in -spread..=spread {
            let idx = center + offset;
            if idx < 0 || idx >= self.bins.len() as isize {
                continue;
            }
            let u_idx = idx as usize;
            let dist = (offset.abs() as f32) / ((spread + 1) as f32);
            let weight = (1.0 - dist * dist).max(0.0);
            let cap = self.local_cap(u_idx);
            if cap <= 0.1 {
                continue;
            }
            let cell = &mut self.bins[u_idx];
            let compression = 1.0 - (*cell / cap).clamp(0.0, 0.94) * 0.68;
            *cell = (*cell + volume * weight * compression).min(cap);
        }

        let left = (center - spread - 6).max(0) as usize;
        let right = (center + spread + 6).min(self.bins.len() as isize - 1) as usize;
        self.relax_range(left, right)
    }

    pub fn step_smoothing(&mut self, dt: f32) -> EdgeOverflow {
        let decay = NATURAL_DECAY_PER_SEC * dt;
        if decay > 0.0 {
            for h in &mut self.bins {
                *h = (*h - decay).max(0.0);
            }
        }
        if self.bins.len() > 2 {
            let mut total = self.relax_range(0, self.bins.len() - 1);
            let second = self.relax_range_reverse(0, self.bins.len() - 1);
            total.left += second.left;
            total.right += second.right;
            return total;
        }
        EdgeOverflow::default()
    }

    fn local_cap(&self, idx: usize) -> f32 {
        if !self.open_edges {
            let wave =
                1.0 + 0.14 * ((idx as f32) * 0.055).sin() + 0.08 * ((idx as f32) * 0.13).cos();
            return self.max_height * wave;
        }

        let len = self.bins.len();
        if len <= 2 {
            return 0.0;
        }
        let dist_edge = idx.min(len - 1 - idx) as f32;
        let slope_envelope = dist_edge * self.max_slope_delta;
        let wave = 0.88 + 0.12 * ((idx as f32) * 0.07).sin() + 0.07 * ((idx as f32) * 0.17).cos();
        (self.max_height * wave).min(slope_envelope)
    }

    fn relax_range(&mut self, start: usize, end: usize) -> EdgeOverflow {
        let mut overflow = EdgeOverflow::default();
        if self.bins.len() < 2 {
            return overflow;
        }

        if self.open_edges && start == 0 && self.bins[0] > self.max_slope_delta * 0.5 {
            let spill = self.bins[0] - self.max_slope_delta * 0.25;
            self.bins[0] -= spill;
            overflow.left += spill;
        }

        for i in start..end {
            let diff = self.bins[i] - self.bins[i + 1];
            if diff > self.max_slope_delta {
                let transfer = (diff - self.max_slope_delta) * 0.48;
                self.bins[i] -= transfer;
                self.bins[i + 1] += transfer;
            } else if diff < -self.max_slope_delta {
                let transfer = (-diff - self.max_slope_delta) * 0.48;
                self.bins[i + 1] -= transfer;
                self.bins[i] += transfer;
            }
        }

        let last = self.bins.len() - 1;
        if self.open_edges && end == last && self.bins[last] > self.max_slope_delta * 0.5 {
            let spill = self.bins[last] - self.max_slope_delta * 0.25;
            self.bins[last] -= spill;
            overflow.right += spill;
        }

        overflow
    }

    fn relax_range_reverse(&mut self, start: usize, end: usize) -> EdgeOverflow {
        let mut overflow = EdgeOverflow::default();
        if self.bins.len() < 2 {
            return overflow;
        }

        for i in (start..end).rev() {
            let diff = self.bins[i] - self.bins[i + 1];
            if diff > self.max_slope_delta {
                let transfer = (diff - self.max_slope_delta) * 0.48;
                self.bins[i] -= transfer;
                self.bins[i + 1] += transfer;
            } else if diff < -self.max_slope_delta {
                let transfer = (-diff - self.max_slope_delta) * 0.48;
                self.bins[i + 1] -= transfer;
                self.bins[i] += transfer;
            }
        }

        if self.open_edges {
            if self.bins[0] > self.max_slope_delta * 0.35 {
                overflow.left += self.bins[0];
                self.bins[0] = 0.0;
            }
            let last = self.bins.len() - 1;
            if self.bins[last] > self.max_slope_delta * 0.35 {
                overflow.right += self.bins[last];
                self.bins[last] = 0.0;
            }
        }

        overflow
    }
}

#[derive(Debug, Clone)]
pub struct WindowShelf {
    pub collider: WindowCollider,
    pub map: HeightMap,
    left_spill_accum: f32,
    right_spill_accum: f32,
}

#[derive(Debug)]
pub struct AccumulationState {
    pub ground: HeightMap,
    shelves: HashMap<u64, WindowShelf>,
    ordered_ids: Vec<u64>,
}

impl AccumulationState {
    pub fn new(screen_width: i32, max_drift_height: f32) -> Self {
        Self {
            ground: HeightMap::new(screen_width, max_drift_height),
            shelves: HashMap::new(),
            ordered_ids: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.ground.clear();
        for shelf in self.shelves.values_mut() {
            shelf.map.clear();
            shelf.left_spill_accum = 0.0;
            shelf.right_spill_accum = 0.0;
        }
    }

    pub fn resize_screen(&mut self, screen_width: i32, max_drift_height: f32) {
        self.ground.resize(screen_width);
        self.ground.set_max_height(max_drift_height);
        let shelf_cap = Self::shelf_cap_for(max_drift_height);
        for shelf in self.shelves.values_mut() {
            shelf.map.set_max_height(shelf_cap);
        }
    }

    fn shelf_cap_for(max_drift_height: f32) -> f32 {
        (max_drift_height * 0.38).clamp(8.0, 36.0)
    }

    pub fn shelves_iter(&self) -> impl Iterator<Item = &WindowShelf> {
        self.ordered_ids
            .iter()
            .filter_map(|id| self.shelves.get(id))
    }

    pub fn sync_windows(
        &mut self,
        windows_top_to_bottom: &[WindowCollider],
        cfg: &Config,
        shed_out: &mut Vec<Flake>,
    ) {
        if !cfg.accumulation_enabled || !cfg.window_accumulation_enabled {
            for shelf in self.shelves.values() {
                Self::emit_shed_flakes(&shelf.collider, &shelf.map, 0.0, 0.0, 1.0, cfg, shed_out);
            }
            self.shelves.clear();
            self.ordered_ids.clear();
            return;
        }

        let shelf_cap = Self::shelf_cap_for(cfg.max_drift_height);
        let mut next_shelves = HashMap::with_capacity(windows_top_to_bottom.len());
        let mut next_order = Vec::with_capacity(windows_top_to_bottom.len());

        for &win in windows_top_to_bottom {
            if win.width < 48 || win.height < 22 {
                continue;
            }
            next_order.push(win.id);

            if let Some(mut prev) = self.shelves.remove(&win.id) {
                let dx = (win.x - prev.collider.x) as f32;
                let dy = (win.y - prev.collider.y) as f32;
                let dw = (win.width - prev.collider.width).abs();
                let distance = dx.hypot(dy);

                if distance > 28.0 || dw > 24 {
                    let impulse_vx = (dx * 3.2).clamp(-220.0, 220.0);
                    let impulse_vy = (dy.max(0.0) * 2.5).clamp(0.0, 180.0);
                    Self::emit_shed_flakes(
                        &prev.collider,
                        &prev.map,
                        impulse_vx,
                        impulse_vy,
                        1.0,
                        cfg,
                        shed_out,
                    );
                    prev.map = HeightMap::new_open_ledge(win.width, shelf_cap);
                } else if distance > 3.0 || dw > 0 {
                    let shake_ratio = (distance / 32.0).clamp(0.18, 0.65);
                    Self::emit_shed_flakes(
                        &prev.collider,
                        &prev.map,
                        dx * 2.0,
                        dy.max(0.0) * 1.5,
                        shake_ratio,
                        cfg,
                        shed_out,
                    );
                    for h in &mut prev.map.bins {
                        *h *= 1.0 - shake_ratio * 0.75;
                    }
                    prev.map.resize(win.width);
                    prev.map.set_max_height(shelf_cap);
                } else {
                    prev.map.set_max_height(shelf_cap);
                }

                prev.collider = win;
                next_shelves.insert(win.id, prev);
            } else {
                next_shelves.insert(
                    win.id,
                    WindowShelf {
                        collider: win,
                        map: HeightMap::new_open_ledge(win.width, shelf_cap),
                        left_spill_accum: 0.0,
                        right_spill_accum: 0.0,
                    },
                );
            }
        }

        for removed in self.shelves.values() {
            Self::emit_shed_flakes(
                &removed.collider,
                &removed.map,
                0.0,
                20.0,
                1.0,
                cfg,
                shed_out,
            );
        }

        self.shelves = next_shelves;
        self.ordered_ids = next_order;
    }

    pub fn try_collide_and_deposit(
        &mut self,
        prev_y: f32,
        flake: &Flake,
        screen_height: f32,
        cfg: &Config,
        shed_out: &mut Vec<Flake>,
    ) -> bool {
        if !cfg.accumulation_enabled {
            return false;
        }

        if cfg.window_accumulation_enabled {
            for idx in 0..self.ordered_ids.len() {
                let id = self.ordered_ids[idx];
                let Some(shelf) = self.shelves.get(&id) else {
                    continue;
                };
                let win = shelf.collider;
                let corner_inset = 10;
                if (flake.x as i32) < win.x + corner_inset
                    || (flake.x as i32) >= win.right() - corner_inset
                {
                    continue;
                }
                let local_x = flake.x - win.x as f32;
                let surface_y = win.y as f32 - shelf.map.height_at(local_x);

                if prev_y <= surface_y + 4.0 && flake.y + flake.radius >= surface_y {
                    let occluded = self.ordered_ids[..idx].iter().any(|higher_id| {
                        self.shelves.get(higher_id).is_some_and(|higher| {
                            higher.collider.contains_point(flake.x, surface_y)
                        })
                    });
                    if !occluded {
                        if let Some(target) = self.shelves.get_mut(&id) {
                            let overflow = target.map.deposit(local_x, flake.radius);
                            Self::handle_edge_overflow(target, overflow, cfg, shed_out);
                        }
                        return true;
                    }
                }
            }
        }

        let ground_base = (screen_height - cfg.bottom_offset).max(0.0);
        let ground_surface = ground_base - self.ground.height_at(flake.x);
        if flake.y + flake.radius >= ground_surface {
            let _ = self.ground.deposit(flake.x, flake.radius);
            return true;
        }

        false
    }

    pub fn step_smoothing(&mut self, dt: f32, cfg: &Config, shed_out: &mut Vec<Flake>) {
        let _ = self.ground.step_smoothing(dt);
        for shelf in self.shelves.values_mut() {
            let overflow = shelf.map.step_smoothing(dt);
            Self::handle_edge_overflow(shelf, overflow, cfg, shed_out);
        }
    }

    fn handle_edge_overflow(
        shelf: &mut WindowShelf,
        overflow: EdgeOverflow,
        cfg: &Config,
        shed_out: &mut Vec<Flake>,
    ) {
        shelf.left_spill_accum += overflow.left;
        shelf.right_spill_accum += overflow.right;

        while shelf.left_spill_accum >= 2.6 {
            shelf.left_spill_accum -= 2.6;
            if shed_out.len() < 700 {
                let x = shelf.collider.x as f32 + rand_range(-3.0, 4.0);
                let y = shelf.collider.y as f32 + rand_range(0.0, 4.0);
                shed_out.push(Flake::spawn_shed(
                    x,
                    y,
                    rand_range(-38.0, -10.0),
                    rand_range(12.0, 35.0),
                    cfg,
                ));
            }
        }

        while shelf.right_spill_accum >= 2.6 {
            shelf.right_spill_accum -= 2.6;
            if shed_out.len() < 700 {
                let x = shelf.collider.right() as f32 + rand_range(-4.0, 3.0);
                let y = shelf.collider.y as f32 + rand_range(0.0, 4.0);
                shed_out.push(Flake::spawn_shed(
                    x,
                    y,
                    rand_range(10.0, 38.0),
                    rand_range(12.0, 35.0),
                    cfg,
                ));
            }
        }
    }

    fn emit_shed_flakes(
        collider: &WindowCollider,
        map: &HeightMap,
        impulse_vx: f32,
        impulse_vy: f32,
        fraction: f32,
        cfg: &Config,
        out: &mut Vec<Flake>,
    ) {
        let max_budget = 220usize;
        let mut spawned = 0usize;

        for (idx, &height) in map.bins().iter().enumerate().step_by(2) {
            if height < 1.5 || spawned >= max_budget {
                continue;
            }
            if fraction < 0.99 && fastrand::f32() > fraction {
                continue;
            }
            let count = ((height * fraction) / 7.5).ceil() as usize;
            let base_x = collider.x as f32 + (idx as f32) * BIN_WIDTH;
            for _ in 0..count.min(4) {
                if spawned >= max_budget {
                    break;
                }
                let x = base_x + rand_range(-2.0, 2.0);
                let y = collider.y as f32 - rand_range(0.0, height);
                out.push(Flake::spawn_shed(x, y, impulse_vx, impulse_vy, cfg));
                spawned += 1;
            }
        }
    }
}
