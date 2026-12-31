use crate::config::{Config, FlakeStyle, OverlayLayer, SnowColor};
use crate::core::accumulation::{BIN_WIDTH, HeightMap};
use crate::core::cat::ActiveCat;
use crate::core::collider::WindowCollider;
use crate::core::flake::{CrystalKind, Flake};
use crate::core::simulation::Simulation;
use cairo::{Context, Format, ImageSurface, LineCap, Operator, Region};
use gdk::Monitor;
use gtk::prelude::*;
use gtk::{Window, WindowType};
use gtk_layer_shell::LayerShell;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_3, TAU};
use std::rc::Rc;

const ANGLE_BUCKETS: u8 = 16;

#[derive(Clone)]
pub struct SharedOverlayEnv {
    pub config: Config,
    pub paused_or_hidden: bool,
    pub windows_top_to_bottom: Vec<WindowCollider>,
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct SpriteKey {
    kind_code: u8,
    radius_half_px: u16,
    angle_bucket: u8,
}

struct CachedSprite {
    surface: ImageSurface,
    half_extent: f64,
}

struct FlakeSpriteCache {
    color_bits: (u16, u16, u16),
    sprites: HashMap<SpriteKey, CachedSprite>,
}

impl FlakeSpriteCache {
    fn new() -> Self {
        Self {
            color_bits: (0, 0, 0),
            sprites: HashMap::with_capacity(256),
        }
    }

    fn quantize_color(c: SnowColor) -> (u16, u16, u16) {
        (
            (c.r * 1000.0).round() as u16,
            (c.g * 1000.0).round() as u16,
            (c.b * 1000.0).round() as u16,
        )
    }

    fn ensure_color(&mut self, color: SnowColor) {
        let bits = Self::quantize_color(color);
        if self.color_bits != bits {
            self.color_bits = bits;
            self.sprites.clear();
        }
    }

    fn get_or_insert(
        &mut self,
        flake: &Flake,
        style: FlakeStyle,
        color: SnowColor,
    ) -> Option<&CachedSprite> {
        self.ensure_color(color);

        let is_dot = style == FlakeStyle::ClassicDots
            || flake.kind == CrystalKind::SoftPuff
            || flake.radius < 1.6;
        let kind_code = if is_dot {
            0
        } else {
            match flake.kind {
                CrystalKind::SoftPuff => 0,
                CrystalKind::Dendrite => 1,
                CrystalKind::StarPlate => 2,
                CrystalKind::FernStar => 3,
            }
        };

        let radius_half_px = (flake.radius * 2.0).round().clamp(2.0, 44.0) as u16;
        let angle_bucket = if kind_code == 0 {
            0
        } else {
            let period = std::f32::consts::FRAC_PI_3;
            let wrapped = flake.angle.rem_euclid(period);
            (((wrapped / period) * f32::from(ANGLE_BUCKETS)).floor() as u8).min(ANGLE_BUCKETS - 1)
        };

        let key = SpriteKey {
            kind_code,
            radius_half_px,
            angle_bucket,
        };

        if let std::collections::hash_map::Entry::Vacant(slot) = self.sprites.entry(key) {
            slot.insert(build_cairo_sprite(key, color)?);
        }

        self.sprites.get(&key)
    }
}

fn build_cairo_sprite(key: SpriteKey, color: SnowColor) -> Option<CachedSprite> {
    let rad = f64::from(key.radius_half_px) * 0.5;
    let pad = 2.0;
    let size = ((rad + pad) * 2.0).ceil() as i32;
    let surface = ImageSurface::create(Format::ARgb32, size, size).ok()?;
    let cr = Context::new(&surface).ok()?;

    let center = f64::from(size) * 0.5;
    cr.set_line_cap(LineCap::Round);
    cr.set_source_rgba(color.r, color.g, color.b, 1.0);

    if key.kind_code == 0 {
        cr.arc(center, center, rad * 0.85, 0.0, TAU);
        let _ = cr.fill();
    } else {
        let stroke_w = (rad * 0.16).clamp(0.85, 2.2);
        cr.set_line_width(stroke_w);

        let base_angle = (f64::from(key.angle_bucket) / f64::from(ANGLE_BUCKETS)) * FRAC_PI_3;
        cr.new_path();

        for arm in 0..6 {
            let theta = base_angle + (arm as f64) * FRAC_PI_3;
            let (sin_t, cos_t) = theta.sin_cos();

            cr.move_to(center, center);
            cr.line_to(center + cos_t * rad, center + sin_t * rad);

            match key.kind_code {
                1 => {
                    add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.56, rad * 0.36);
                    if rad > 5.0 {
                        add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.80, rad * 0.22);
                    }
                }
                2 => {
                    let next_theta = theta + FRAC_PI_3;
                    let plate_r = rad * 0.42;
                    cr.move_to(center + cos_t * plate_r, center + sin_t * plate_r);
                    cr.line_to(
                        center + next_theta.cos() * plate_r,
                        center + next_theta.sin() * plate_r,
                    );
                    add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.68, rad * 0.25);
                }
                _ => {
                    add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.38, rad * 0.34);
                    add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.64, rad * 0.28);
                    if rad > 5.2 {
                        add_branch_pair_cairo(&cr, (center, center), theta, rad * 0.84, rad * 0.17);
                    }
                }
            }
        }
        let _ = cr.stroke();

        cr.arc(center, center, (rad * 0.18).max(0.9), 0.0, TAU);
        let _ = cr.fill();
    }

    drop(cr);
    Some(CachedSprite {
        surface,
        half_extent: center,
    })
}

pub struct MonitorOverlay {
    window: Window,
    simulation: Rc<RefCell<Simulation>>,
    applied_layer: OverlayLayer,
    is_layer_shell: bool,
}

impl MonitorOverlay {
    pub fn new(monitor: &Monitor, env: Rc<RefCell<SharedOverlayEnv>>) -> Self {
        let geom = monitor.geometry();
        let origin_x = geom.x();
        let origin_y = geom.y();
        let initial_cfg = env.borrow().config.clone();

        let simulation = Rc::new(RefCell::new(Simulation::new(
            geom.width(),
            geom.height(),
            &initial_cfg,
        )));

        let window = Window::new(WindowType::Toplevel);
        window.set_title("Snowdrift Overlay");
        window.set_app_paintable(true);
        window.set_decorated(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_accept_focus(false);
        window.set_focus_on_map(false);

        if let Some(screen) = GtkWindowExt::screen(&window)
            && let Some(visual) = screen.rgba_visual()
        {
            window.set_visual(Some(&visual));
        }

        let is_layer_shell = gtk_layer_shell::is_supported();
        if is_layer_shell {
            window.init_layer_shell();
            window.set_monitor(monitor);
            window.set_layer(to_gtk_layer(initial_cfg.layer));
            window.set_keyboard_mode(gtk_layer_shell::KeyboardMode::None);
            window.set_anchor(gtk_layer_shell::Edge::Top, true);
            window.set_anchor(gtk_layer_shell::Edge::Bottom, true);
            window.set_anchor(gtk_layer_shell::Edge::Left, true);
            window.set_anchor(gtk_layer_shell::Edge::Right, true);
            window.set_exclusive_zone(-1);
            window.set_namespace("snowdrift");
        } else {
            window.set_default_size(geom.width(), geom.height());
            window.move_(geom.x(), geom.y());
            apply_x11_layer(&window, initial_cfg.layer);
            window.stick();
        }

        window.connect_realize(|widget| {
            apply_click_through(widget);
        });
        window.connect_size_allocate({
            let sim_ref = Rc::clone(&simulation);
            let env_ref = Rc::clone(&env);
            move |widget, alloc| {
                apply_click_through(widget);
                let mut sim = sim_ref.borrow_mut();
                if alloc.width() != sim.width() || alloc.height() != sim.height() {
                    let cfg = env_ref.borrow().config.clone();
                    sim.resize(alloc.width(), alloc.height(), &cfg);
                }
            }
        });

        // Sync directly with the monitor's compositor VSync via GTK FrameClock
        {
            let sim_tick = Rc::clone(&simulation);
            let env_tick = Rc::clone(&env);
            let last_frame_us: Cell<Option<i64>> = Cell::new(None);
            let was_hidden = Cell::new(false);

            window.add_tick_callback(move |win, clock| {
                let now_us = clock.frame_time();
                let dt = match last_frame_us.get() {
                    Some(prev) if now_us > prev => ((now_us - prev) as f32 / 1_000_000.0).min(0.05),
                    _ => 1.0 / 60.0,
                };
                last_frame_us.set(Some(now_us));

                let snap = env_tick.borrow();
                if !snap.paused_or_hidden {
                    was_hidden.set(false);
                    let local_windows: Vec<WindowCollider> = snap
                        .windows_top_to_bottom
                        .iter()
                        .map(|w| WindowCollider {
                            id: w.id,
                            x: w.x - origin_x,
                            y: w.y - origin_y,
                            width: w.width,
                            height: w.height,
                        })
                        .collect();

                    let mut sim = sim_tick.borrow_mut();
                    sim.sync_windows(&local_windows, &snap.config);
                    sim.step(dt, &snap.config);
                    win.queue_draw();
                } else if !was_hidden.get() {
                    was_hidden.set(true);
                    win.queue_draw();
                }

                glib::ControlFlow::Continue
            });
        }

        let sim_draw = Rc::clone(&simulation);
        let env_draw = Rc::clone(&env);
        let sprite_cache = Rc::new(RefCell::new(FlakeSpriteCache::new()));

        window.connect_draw(move |_, cr| {
            cr.set_operator(Operator::Source);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            let _ = cr.paint();
            cr.set_operator(Operator::Over);

            let snap = env_draw.borrow();
            if snap.paused_or_hidden {
                return glib::Propagation::Proceed;
            }

            let sim = sim_draw.borrow();
            let mut cache = sprite_cache.borrow_mut();
            render_simulation(cr, &sim, &snap.config, &mut cache);
            glib::Propagation::Proceed
        });

        window.show_all();

        Self {
            window,
            simulation,
            applied_layer: initial_cfg.layer,
            is_layer_shell,
        }
    }

    pub fn sync_layer(&mut self, layer: OverlayLayer) {
        if self.applied_layer != layer {
            self.applied_layer = layer;
            if self.is_layer_shell {
                self.window.set_layer(to_gtk_layer(layer));
            } else {
                apply_x11_layer(&self.window, layer);
            }
            apply_click_through(&self.window);
        }
    }

    pub fn clear_snow(&self) {
        self.simulation.borrow_mut().clear_snow();
        self.window.queue_draw();
    }

    pub fn summon_cat(&self) {
        self.simulation.borrow_mut().summon_cat();
        self.window.queue_draw();
    }

    pub fn destroy(self) {
        self.window.close();
    }
}

fn to_gtk_layer(layer: OverlayLayer) -> gtk_layer_shell::Layer {
    match layer {
        OverlayLayer::Bottom => gtk_layer_shell::Layer::Bottom,
        OverlayLayer::Top => gtk_layer_shell::Layer::Overlay,
    }
}

fn apply_x11_layer(window: &Window, layer: OverlayLayer) {
    match layer {
        OverlayLayer::Bottom => {
            window.set_keep_above(false);
            window.set_keep_below(true);
        }
        OverlayLayer::Top => {
            window.set_keep_below(false);
            window.set_keep_above(true);
        }
    }
}

fn apply_click_through<W: IsA<gtk::Widget>>(widget: &W) {
    let empty = Region::create();
    widget.input_shape_combine_region(Some(&empty));
    if let Some(gdk_win) = widget.window() {
        gdk_win.input_shape_combine_region(&empty, 0, 0);
        gdk_win.set_pass_through(true);
    }
}

fn render_simulation(cr: &Context, sim: &Simulation, cfg: &Config, cache: &mut FlakeSpriteCache) {
    let r = cfg.color.r;
    let g = cfg.color.g;
    let b = cfg.color.b;
    let base_opacity = f64::from(cfg.opacity);

    cr.set_line_cap(LineCap::Round);

    for flake in sim.flakes() {
        let alpha = (f64::from(flake.alpha) * base_opacity).clamp(0.0, 1.0);
        if let Some(sprite) = cache.get_or_insert(flake, cfg.flake_style, cfg.color) {
            let dst_x = f64::from(flake.x) - sprite.half_extent;
            let dst_y = f64::from(flake.y) - sprite.half_extent;
            if cr.set_source_surface(&sprite.surface, dst_x, dst_y).is_ok() {
                let _ = cr.paint_with_alpha(alpha);
            }
        }
    }

    let ground_y = (sim.height() as f32 - cfg.bottom_offset).max(0.0);

    if cfg.accumulation_enabled {
        draw_heightmap(
            cr,
            &sim.accumulation.ground,
            0.0,
            ground_y,
            (r, g, b, base_opacity),
        );

        if cfg.window_accumulation_enabled {
            for shelf in sim.accumulation.shelves_iter() {
                draw_heightmap(
                    cr,
                    &shelf.map,
                    shelf.collider.x as f32,
                    shelf.collider.y as f32,
                    (r, g, b, base_opacity),
                );
            }
        }
    }

    if let Some(cat) = sim.active_cat() {
        draw_cat_and_snowball_cairo(cr, cat, f64::from(ground_y), (r, g, b, base_opacity));
    }
}

fn add_branch_pair_cairo(
    cr: &Context,
    center: (f64, f64),
    arm_angle: f64,
    dist: f64,
    branch_len: f64,
) {
    let bx = center.0 + arm_angle.cos() * dist;
    let by = center.1 + arm_angle.sin() * dist;
    let spread = 0.62;

    for sign in [-1.0, 1.0] {
        let b_angle = arm_angle + sign * spread;
        cr.move_to(bx, by);
        cr.line_to(
            bx + b_angle.cos() * branch_len,
            by + b_angle.sin() * branch_len,
        );
    }
}

fn draw_cat_and_snowball_cairo(
    cr: &Context,
    cat: ActiveCat,
    ground_y: f64,
    snow_rgba: (f64, f64, f64, f64),
) {
    let (sr, sg, sb, base_opacity) = snow_rgba;
    let ball_r = f64::from(cat.snowball_radius);
    let ball_cx = f64::from(cat.snowball_x);
    let ball_cy = ground_y - ball_r + 1.5;

    // Rolling snowball shadow
    cr.set_source_rgba(0.05, 0.08, 0.14, 0.28);
    cr.save().ok();
    cr.translate(ball_cx, ground_y - 1.0);
    cr.scale(ball_r * 0.95, 3.2);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    cr.restore().ok();
    let _ = cr.fill();

    // Fluffy rolling snowball matching exact snowdrift color (single uniform fill)
    let body_alpha = (0.78 * base_opacity + 0.14).clamp(0.28, 0.96);
    let crest_alpha = (0.92 * base_opacity + 0.16).clamp(0.45, 1.0);
    let rot = f64::from(cat.snowball_angle);

    cr.new_path();
    let steps = 28;
    for i in 0..steps {
        let theta = (i as f64 / steps as f64) * TAU;
        let rel = theta - rot;
        let wobble = 1.0 + 0.035 * (rel * 3.0).sin() + 0.022 * (rel * 5.0 + 1.1).cos();
        let px = ball_cx + theta.cos() * (ball_r * wobble);
        let py = ball_cy + theta.sin() * (ball_r * wobble);
        if i == 0 {
            cr.move_to(px, py);
        } else {
            cr.line_to(px, py);
        }
    }
    cr.close_path();

    cr.set_source_rgba(sr * 0.93, sg * 0.96, sb, body_alpha);
    let _ = cr.fill_preserve();

    cr.set_source_rgba(1.0, 1.0, 1.0, crest_alpha);
    cr.set_line_width(2.0);
    let _ = cr.stroke();

    // Subtle crisp white snow swirl line showing rotation without dark spots
    cr.set_source_rgba(1.0, 1.0, 1.0, (crest_alpha * 0.75).clamp(0.3, 0.95));
    cr.set_line_width(1.6);
    cr.new_path();
    for i in 0..=14 {
        let t = i as f64 / 14.0;
        let a = rot + t * 3.6;
        let r_curr = ball_r * (0.18 + 0.52 * t);
        let px = ball_cx + a.cos() * r_curr;
        let py = ball_cy + a.sin() * r_curr;
        if i == 0 {
            cr.move_to(px, py);
        } else {
            cr.line_to(px, py);
        }
    }
    let _ = cr.stroke();

    // Cat pushing the snowball
    let _ = cr.save();
    let bob = (f64::from(cat.phase) * 2.0).sin().abs() * 2.0;
    cr.translate(f64::from(cat.x), ground_y - bob);
    cr.scale(f64::from(cat.dir), 1.0);

    let leg_swing = f64::from(cat.phase).sin() * 6.2;
    let push_a = f64::from(cat.paw_push_phase).sin();
    let push_b = (f64::from(cat.paw_push_phase) + std::f64::consts::PI).sin();
    let tail_sway = (f64::from(cat.phase) * 1.4).sin();

    // Soft shadow under cat
    cr.set_source_rgba(0.05, 0.07, 0.12, 0.32);
    cr.save().ok();
    cr.translate(-2.0, bob);
    cr.scale(24.0, 3.2);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    cr.restore().ok();
    let _ = cr.fill();

    // Graceful raised S-curved tail in the air (never touching the ground!)
    let tail_tip_x = -26.0 + tail_sway * 5.5;
    let tail_tip_y = -42.0 + (tail_sway * 0.7).cos() * 2.5;
    cr.set_source_rgba(0.14, 0.16, 0.22, 0.98);
    cr.set_line_width(6.2);
    cr.set_line_cap(LineCap::Round);
    cr.new_path();
    cr.move_to(-17.0, -19.0);
    cr.curve_to(
        -31.0,
        -22.0,
        -34.0 + tail_sway * 3.0,
        -35.0,
        tail_tip_x,
        tail_tip_y,
    );
    let _ = cr.stroke();

    // White fluffy tip high up on the tail
    cr.set_source_rgba(0.95, 0.97, 1.0, 0.96);
    cr.arc(tail_tip_x, tail_tip_y, 3.3, 0.0, TAU);
    let _ = cr.fill();

    // Back walking legs (behind body)
    cr.set_source_rgba(0.11, 0.13, 0.18, 0.96);
    cr.set_line_width(5.0);
    draw_leg_cairo(cr, -13.0, -13.0, -14.0 - leg_swing, -2.0);

    // Reaching back-side front arm pushing snowball
    let reach_y_base = (-13.0 - (ball_r * 0.22).min(7.0)).clamp(-21.0, -12.0);
    let arm_back_x = 25.0 + push_b * 3.8;
    let arm_back_y = reach_y_base + push_b.abs() * 2.2;
    draw_leg_cairo(cr, 12.0, -16.0, arm_back_x, arm_back_y);
    cr.set_source_rgba(0.92, 0.95, 1.0, 0.95);
    cr.arc(arm_back_x, arm_back_y, 2.6, 0.0, TAU);
    let _ = cr.fill();

    // Slightly leaning body
    cr.set_source_rgba(0.15, 0.17, 0.23, 0.98);
    cr.save().ok();
    cr.translate(-1.0, -18.0);
    cr.rotate(0.08);
    cr.scale(19.0, 11.2);
    cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
    cr.restore().ok();
    let _ = cr.fill();

    // Foreground back leg + white paw
    cr.set_line_width(5.2);
    cr.set_source_rgba(0.15, 0.17, 0.23, 0.98);
    draw_leg_cairo(cr, -11.0, -12.0, -11.0 + leg_swing, -2.0);
    cr.set_source_rgba(0.95, 0.97, 1.0, 0.95);
    cr.arc(-11.0 + leg_swing, -2.0, 2.8, 0.0, TAU);
    let _ = cr.fill();

    // Foreground front paw actively rolling/patting the snowball!
    let arm_front_x = 25.5 + push_a * 4.2;
    let arm_front_y = reach_y_base + 2.5 - push_a * 2.4;
    cr.set_source_rgba(0.15, 0.17, 0.23, 0.98);
    draw_leg_cairo(cr, 11.0, -15.0, arm_front_x, arm_front_y);
    cr.set_source_rgba(0.96, 0.98, 1.0, 0.98);
    cr.arc(arm_front_x, arm_front_y, 2.9, 0.0, TAU);
    let _ = cr.fill();

    // Head
    cr.set_source_rgba(0.15, 0.17, 0.23, 0.98);
    cr.arc(17.5, -26.5, 10.5, 0.0, TAU);
    let _ = cr.fill();

    // Pointy ears
    cr.new_path();
    cr.move_to(10.5, -33.5);
    cr.line_to(12.5, -43.5);
    cr.line_to(18.5, -35.5);
    cr.close_path();
    cr.move_to(18.5, -35.5);
    cr.line_to(24.5, -43.5);
    cr.line_to(26.0, -32.5);
    cr.close_path();
    let _ = cr.fill();

    // Pink inner ear
    cr.set_source_rgba(0.94, 0.65, 0.72, 0.88);
    cr.new_path();
    cr.move_to(20.0, -35.5);
    cr.line_to(23.7, -41.0);
    cr.line_to(24.7, -34.0);
    cr.close_path();
    let _ = cr.fill();

    // Cozy fluttering red winter scarf
    cr.set_source_rgba(0.86, 0.24, 0.28, 0.96);
    cr.set_line_width(4.2);
    cr.new_path();
    cr.move_to(10.5, -19.5);
    cr.line_to(21.5, -18.5);
    let _ = cr.stroke();
    cr.new_path();
    cr.move_to(12.5, -19.0);
    cr.line_to(5.5 - tail_sway * 2.2, -13.0);
    let _ = cr.stroke();

    // Focused glowing amber eye + cute nose
    cr.set_source_rgba(1.0, 0.84, 0.32, 0.98);
    cr.arc(22.0, -27.2, 2.1, 0.0, TAU);
    let _ = cr.fill();

    cr.set_source_rgba(0.08, 0.08, 0.1, 1.0);
    cr.arc(22.6, -27.0, 0.9, 0.0, TAU);
    let _ = cr.fill();

    cr.set_source_rgba(0.96, 0.66, 0.72, 0.95);
    cr.arc(27.3, -24.8, 1.3, 0.0, TAU);
    let _ = cr.fill();

    let _ = cr.restore();
}

fn draw_leg_cairo(cr: &Context, x0: f64, y0: f64, x1: f64, y1: f64) {
    cr.new_path();
    cr.move_to(x0, y0);
    cr.line_to(x1, y1);
    let _ = cr.stroke();
}

fn draw_heightmap(
    cr: &Context,
    map: &HeightMap,
    offset_x: f32,
    baseline_y: f32,
    rgba: (f64, f64, f64, f64),
) {
    if !map.has_snow() {
        return;
    }
    let (r, g, b, base_opacity) = rgba;
    let bins = map.bins();
    let total_width = (bins.len() as f32) * BIN_WIDTH;
    let step = if bins.len() > 400 { 2 } else { 1 };

    let body_alpha = (0.78 * base_opacity + 0.14).clamp(0.28, 0.96);
    cr.set_source_rgba(r * 0.93, g * 0.96, b, body_alpha);

    cr.new_path();
    cr.move_to(f64::from(offset_x), f64::from(baseline_y));

    for idx in (0..bins.len()).step_by(step) {
        let x = offset_x + (idx as f32) * BIN_WIDTH;
        let y = baseline_y - bins[idx];
        cr.line_to(f64::from(x), f64::from(y));
    }
    if !(bins.len() - 1).is_multiple_of(step) {
        let last = bins.len() - 1;
        cr.line_to(
            f64::from(offset_x + (last as f32) * BIN_WIDTH),
            f64::from(baseline_y - bins[last]),
        );
    }

    cr.line_to(f64::from(offset_x + total_width), f64::from(baseline_y));
    cr.close_path();
    let _ = cr.fill();

    // Soft bright snow crest highlight along the top ridge
    let crest_alpha = (0.92 * base_opacity + 0.16).clamp(0.45, 1.0);
    cr.set_source_rgba(1.0, 1.0, 1.0, crest_alpha);
    cr.set_line_width(2.0);
    cr.new_path();
    let mut drawing = false;
    for idx in (0..bins.len()).step_by(step) {
        let h = bins[idx];
        let x = f64::from(offset_x + (idx as f32) * BIN_WIDTH);
        let y = f64::from(baseline_y - h);
        if h > 0.6 {
            if !drawing {
                cr.move_to(x, y);
                drawing = true;
            } else {
                cr.line_to(x, y);
            }
        } else {
            drawing = false;
        }
    }
    let _ = cr.stroke();
}
