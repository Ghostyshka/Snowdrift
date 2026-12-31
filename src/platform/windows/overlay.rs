use crate::config::{Config, FlakeStyle, OverlayLayer, SnowColor};
use crate::core::accumulation::{BIN_WIDTH, HeightMap};
use crate::core::cat::ActiveCat;
use crate::core::collider::WindowCollider;
use crate::core::flake::{CrystalKind, Flake};
use crate::core::simulation::Simulation;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_3;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use tiny_skia::{
    Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Stroke, Transform,
};

const ANGLE_BUCKETS: u8 = 16;

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct SpriteKey {
    kind_code: u8,
    radius_half_px: u16,
    angle_bucket: u8,
}

struct SkiaSpriteCache {
    color_bits: (u16, u16, u16),
    sprites: HashMap<SpriteKey, (Pixmap, i32)>,
}

impl SkiaSpriteCache {
    fn new() -> Self {
        Self {
            color_bits: (0, 0, 0),
            sprites: HashMap::with_capacity(256),
        }
    }

    fn get_or_insert(
        &mut self,
        flake: &Flake,
        style: FlakeStyle,
        color: SnowColor,
    ) -> Option<&(Pixmap, i32)> {
        let bits = (
            (color.r * 1000.0).round() as u16,
            (color.g * 1000.0).round() as u16,
            (color.b * 1000.0).round() as u16,
        );
        if self.color_bits != bits {
            self.color_bits = bits;
            self.sprites.clear();
        }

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
            let wrapped = flake.angle.rem_euclid(FRAC_PI_3);
            (((wrapped / FRAC_PI_3) * f32::from(ANGLE_BUCKETS)).floor() as u8)
                .min(ANGLE_BUCKETS - 1)
        };
        let key = SpriteKey {
            kind_code,
            radius_half_px,
            angle_bucket,
        };

        if let std::collections::hash_map::Entry::Vacant(slot) = self.sprites.entry(key) {
            let rad = f32::from(radius_half_px) * 0.5;
            let size = ((rad + 2.0) * 2.0).ceil() as u32;
            let mut sprite = Pixmap::new(size, size)?;
            let center = size as f32 * 0.5;
            let template = Flake {
                x: center,
                y: center,
                radius: rad,
                angle: (f32::from(angle_bucket) / f32::from(ANGLE_BUCKETS)) * FRAC_PI_3,
                alpha: 1.0,
                ..*flake
            };
            let mut paint = Paint::default();
            paint.anti_alias = true;
            draw_flake_skia(
                &mut sprite.as_mut(),
                &mut paint,
                &template,
                style,
                (color.r as f32, color.g as f32, color.b as f32, 1.0),
            );
            slot.insert((sprite, (size / 2) as i32));
        }
        self.sprites.get(&key)
    }
}
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, HWND_BOTTOM, HWND_TOPMOST,
    RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub struct Win32Overlay {
    hwnd: HWND,
    origin_x: i32,
    origin_y: i32,
    width: i32,
    height: i32,
    rgba_buffer: Vec<u8>,
    bgra_buffer: Vec<u8>,
    simulation: Simulation,
    applied_layer: OverlayLayer,
    sprite_cache: SkiaSpriteCache,
}

impl Win32Overlay {
    pub fn new(cfg: &Config) -> Self {
        let origin_x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let origin_y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1);
        let height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1);

        let class_name: Vec<u16> = "SnowdriftOverlayClass\0".encode_utf16().collect();
        let title: Vec<u16> = "Snowdrift Overlay\0".encode_utf16().collect();

        let hwnd = unsafe {
            let hinstance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(overlay_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let mut ex_style =
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if cfg.layer == OverlayLayer::Top {
                ex_style |= WS_EX_TOPMOST;
            }

            let created = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                origin_x,
                origin_y,
                width,
                height,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            );
            ShowWindow(created, SW_SHOWNOACTIVATE);
            created
        };

        let byte_len = (width as usize) * (height as usize) * 4;

        Self {
            hwnd,
            origin_x,
            origin_y,
            width,
            height,
            rgba_buffer: vec![0u8; byte_len],
            bgra_buffer: vec![0u8; byte_len],
            simulation: Simulation::new(width, height, cfg),
            applied_layer: cfg.layer,
            sprite_cache: SkiaSpriteCache::new(),
        }
    }

    pub fn hwnd_id(&self) -> u64 {
        self.hwnd as usize as u64
    }

    pub fn clear_snow(&mut self) {
        self.simulation.clear_snow();
    }

    pub fn summon_cat(&mut self) {
        self.simulation.summon_cat();
    }

    pub fn step(
        &mut self,
        dt: f32,
        cfg: &Config,
        paused_or_hidden: bool,
        global_windows: &[WindowCollider],
    ) {
        self.sync_virtual_screen_bounds(cfg);

        if self.applied_layer != cfg.layer {
            self.applied_layer = cfg.layer;
            let insert_after = match cfg.layer {
                OverlayLayer::Top => HWND_TOPMOST,
                OverlayLayer::Bottom => HWND_BOTTOM,
            };
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        if !paused_or_hidden {
            let local_windows: Vec<WindowCollider> = global_windows
                .iter()
                .map(|w| WindowCollider {
                    id: w.id,
                    x: w.x - self.origin_x,
                    y: w.y - self.origin_y,
                    width: w.width,
                    height: w.height,
                })
                .collect();

            self.simulation.sync_windows(&local_windows, cfg);
            self.simulation.step(dt, cfg);
        }

        self.render_and_present(cfg, paused_or_hidden);
    }

    fn sync_virtual_screen_bounds(&mut self, cfg: &Config) {
        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1);
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1);

        if vx != self.origin_x || vy != self.origin_y || vw != self.width || vh != self.height {
            self.origin_x = vx;
            self.origin_y = vy;
            self.width = vw;
            self.height = vh;
            let byte_len = (vw as usize) * (vh as usize) * 4;
            self.rgba_buffer.resize(byte_len, 0);
            self.bgra_buffer.resize(byte_len, 0);
            self.simulation.resize(vw, vh, cfg);
        }
    }

    fn render_and_present(&mut self, cfg: &Config, hidden: bool) {
        self.rgba_buffer.fill(0);

        if !hidden
            && let Some(mut pixmap) =
                PixmapMut::from_bytes(&mut self.rgba_buffer, self.width as u32, self.height as u32)
        {
            draw_simulation_skia(&mut pixmap, &self.simulation, cfg, &mut self.sprite_cache);
        }

        for (src, dst) in self
            .rgba_buffer
            .chunks_exact(4)
            .zip(self.bgra_buffer.chunks_exact_mut(4))
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }

        unsafe {
            let screen_dc = GetDC(null_mut());
            let mem_dc = CreateCompatibleDC(screen_dc);

            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = self.width;
            bmi.bmiHeader.biHeight = -self.height;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;

            let mut bits: *mut c_void = null_mut();
            let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !dib.is_null() && !bits.is_null() {
                std::ptr::copy_nonoverlapping(
                    self.bgra_buffer.as_ptr(),
                    bits.cast::<u8>(),
                    self.bgra_buffer.len(),
                );
                let old_obj = SelectObject(mem_dc, dib);

                let dst_pt = POINT {
                    x: self.origin_x,
                    y: self.origin_y,
                };
                let size = SIZE {
                    cx: self.width,
                    cy: self.height,
                };
                let src_pt = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };

                UpdateLayeredWindow(
                    self.hwnd, screen_dc, &dst_pt, &size, mem_dc, &src_pt, 0, &blend, ULW_ALPHA,
                );

                SelectObject(mem_dc, old_obj);
                DeleteObject(dib);
            }

            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
        }
    }
}

impl Drop for Win32Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn draw_simulation_skia(
    pixmap: &mut PixmapMut,
    sim: &Simulation,
    cfg: &Config,
    cache: &mut SkiaSpriteCache,
) {
    let mut paint = Paint::default();
    paint.anti_alias = true;

    let r = cfg.color.r as f32;
    let g = cfg.color.g as f32;
    let b = cfg.color.b as f32;

    for flake in sim.flakes() {
        let alpha = (flake.alpha * cfg.opacity).clamp(0.0, 1.0);
        if let Some((sprite, half)) = cache.get_or_insert(flake, cfg.flake_style, cfg.color) {
            let sprite_paint = PixmapPaint {
                opacity: alpha,
                ..PixmapPaint::default()
            };
            pixmap.draw_pixmap(
                flake.x as i32 - half,
                flake.y as i32 - half,
                sprite.as_ref(),
                &sprite_paint,
                Transform::identity(),
                None,
            );
        }
    }

    let ground_y = (sim.height() as f32 - cfg.bottom_offset).max(0.0);

    if cfg.accumulation_enabled {
        draw_heightmap_skia(
            pixmap,
            &mut paint,
            &sim.accumulation.ground,
            0.0,
            ground_y,
            (r, g, b, cfg.opacity),
        );

        if cfg.window_accumulation_enabled {
            for shelf in sim.accumulation.shelves_iter() {
                draw_heightmap_skia(
                    pixmap,
                    &mut paint,
                    &shelf.map,
                    shelf.collider.x as f32,
                    shelf.collider.y as f32,
                    (r, g, b, cfg.opacity),
                );
            }
        }
    }

    if let Some(cat) = sim.active_cat() {
        draw_cat_and_snowball_skia(pixmap, cat, ground_y, (r, g, b, cfg.opacity));
    }
}

fn draw_flake_skia(
    pixmap: &mut PixmapMut,
    paint: &mut Paint,
    flake: &Flake,
    style: FlakeStyle,
    rgba: (f32, f32, f32, f32),
) {
    let (r, g, b, alpha) = rgba;
    let cx = flake.x;
    let cy = flake.y;
    let rad = flake.radius;

    if style == FlakeStyle::ClassicDots || flake.kind == CrystalKind::SoftPuff || rad < 1.6 {
        if let Some(core) = Color::from_rgba(r, g, b, alpha) {
            paint.set_color(core);
            if let Some(path) = PathBuilder::from_circle(cx, cy, rad * 0.85) {
                pixmap.fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
            }
        }
        return;
    }

    let Some(color) = Color::from_rgba(r, g, b, alpha) else {
        return;
    };
    paint.set_color(color);

    let mut pb = PathBuilder::new();
    for arm in 0..6 {
        let theta = flake.angle + (arm as f32) * FRAC_PI_3;
        let (sin_t, cos_t) = theta.sin_cos();

        pb.move_to(cx, cy);
        pb.line_to(cx + cos_t * rad, cy + sin_t * rad);

        match flake.kind {
            CrystalKind::Dendrite => {
                add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.56, rad * 0.36);
                if rad > 5.0 {
                    add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.80, rad * 0.22);
                }
            }
            CrystalKind::StarPlate => {
                let next_theta = theta + FRAC_PI_3;
                let plate_r = rad * 0.42;
                pb.move_to(cx + cos_t * plate_r, cy + sin_t * plate_r);
                pb.line_to(
                    cx + next_theta.cos() * plate_r,
                    cy + next_theta.sin() * plate_r,
                );
                add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.68, rad * 0.25);
            }
            CrystalKind::FernStar => {
                add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.38, rad * 0.34);
                add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.64, rad * 0.28);
                if rad > 5.2 {
                    add_branch_pair_skia(&mut pb, (cx, cy), theta, rad * 0.84, rad * 0.17);
                }
            }
            CrystalKind::SoftPuff => {}
        }
    }

    let stroke = Stroke {
        width: (rad * 0.16).clamp(0.85, 2.2),
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    if let Some(path) = pb.finish() {
        pixmap.stroke_path(&path, paint, &stroke, Transform::identity(), None);
    }
    if let Some(center_dot) = PathBuilder::from_circle(cx, cy, (rad * 0.18).max(0.9)) {
        pixmap.fill_path(
            &center_dot,
            paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn add_branch_pair_skia(
    pb: &mut PathBuilder,
    center: (f32, f32),
    arm_angle: f32,
    dist: f32,
    branch_len: f32,
) {
    let bx = center.0 + arm_angle.cos() * dist;
    let by = center.1 + arm_angle.sin() * dist;
    let spread = 0.62_f32;

    for sign in [-1.0_f32, 1.0_f32] {
        let b_angle = arm_angle + sign * spread;
        pb.move_to(bx, by);
        pb.line_to(
            bx + b_angle.cos() * branch_len,
            by + b_angle.sin() * branch_len,
        );
    }
}

fn draw_cat_and_snowball_skia(
    pixmap: &mut PixmapMut,
    cat: ActiveCat,
    ground_y: f32,
    snow_rgba: (f32, f32, f32, f32),
) {
    let (sr, sg, sb, base_opacity) = snow_rgba;
    let mut paint = Paint::default();
    paint.anti_alias = true;

    let ball_r = cat.snowball_radius;
    let ball_cx = cat.snowball_x;
    let ball_cy = ground_y - ball_r + 1.5;
    let body_alpha = (0.78 * base_opacity + 0.14).clamp(0.28, 0.96);
    let crest_alpha = (0.92 * base_opacity + 0.16).clamp(0.45, 1.0);
    let rot = cat.snowball_angle;

    let mut ball_pb = PathBuilder::new();
    let steps = 28;
    for i in 0..steps {
        let theta = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let rel = theta - rot;
        let wobble = 1.0 + 0.035 * (rel * 3.0).sin() + 0.022 * (rel * 5.0 + 1.1).cos();
        let px = ball_cx + theta.cos() * (ball_r * wobble);
        let py = ball_cy + theta.sin() * (ball_r * wobble);
        if i == 0 {
            ball_pb.move_to(px, py);
        } else {
            ball_pb.line_to(px, py);
        }
    }
    ball_pb.close();

    if let Some(ball_path) = ball_pb.finish() {
        if let Some(base_col) = Color::from_rgba(sr * 0.93, sg * 0.96, sb, body_alpha) {
            paint.set_color(base_col);
            pixmap.fill_path(
                &ball_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if let Some(rim_col) = Color::from_rgba(1.0, 1.0, 1.0, crest_alpha) {
            paint.set_color(rim_col);
            let rim_stroke = Stroke {
                width: 2.0,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&ball_path, &paint, &rim_stroke, Transform::identity(), None);
        }
    }

    if let Some(swirl_col) = Color::from_rgba(1.0, 1.0, 1.0, (crest_alpha * 0.75).clamp(0.3, 0.95))
    {
        paint.set_color(swirl_col);
        let mut swirl_pb = PathBuilder::new();
        for i in 0..=14 {
            let t = i as f32 / 14.0;
            let a = rot + t * 3.6;
            let r_curr = ball_r * (0.18 + 0.52 * t);
            let px = ball_cx + a.cos() * r_curr;
            let py = ball_cy + a.sin() * r_curr;
            if i == 0 {
                swirl_pb.move_to(px, py);
            } else {
                swirl_pb.line_to(px, py);
            }
        }
        let swirl_stroke = Stroke {
            width: 1.6,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        if let Some(swirl_path) = swirl_pb.finish() {
            pixmap.stroke_path(
                &swirl_path,
                &paint,
                &swirl_stroke,
                Transform::identity(),
                None,
            );
        }
    }

    let bob = (cat.phase * 2.0).sin().abs() * 2.0;
    let transform = Transform::from_scale(cat.dir, 1.0).post_translate(cat.x, ground_y - bob);

    let leg_swing = cat.phase.sin() * 6.2;
    let push_a = cat.paw_push_phase.sin();
    let push_b = (cat.paw_push_phase + std::f32::consts::PI).sin();
    let tail_sway = (cat.phase * 1.4).sin();

    let dark_fur = Color::from_rgba8(38, 43, 59, 248);
    let back_fur = Color::from_rgba8(28, 33, 46, 245);
    let white = Color::from_rgba8(242, 247, 255, 245);
    let scarf = Color::from_rgba8(220, 62, 72, 245);

    // Raised S-curved tail in the air
    let tail_tip_x = -26.0 + tail_sway * 5.5;
    let tail_tip_y = -42.0 + (tail_sway * 0.7).cos() * 2.5;
    paint.set_color(dark_fur);
    let mut tail_pb = PathBuilder::new();
    tail_pb.move_to(-17.0, -19.0);
    tail_pb.cubic_to(
        -31.0,
        -22.0,
        -34.0 + tail_sway * 3.0,
        -35.0,
        tail_tip_x,
        tail_tip_y,
    );
    let tail_stroke = Stroke {
        width: 6.2,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    if let Some(path) = tail_pb.finish() {
        pixmap.stroke_path(&path, &paint, &tail_stroke, transform, None);
    }

    paint.set_color(white);
    if let Some(tip) = PathBuilder::from_circle(tail_tip_x, tail_tip_y, 3.3) {
        pixmap.fill_path(&tip, &paint, FillRule::Winding, transform, None);
    }

    let leg_stroke = Stroke {
        width: 5.2,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    paint.set_color(back_fur);
    stroke_line_skia(
        pixmap,
        &paint,
        &leg_stroke,
        transform,
        (-13.0, -13.0, -14.0 - leg_swing, -2.0),
    );

    let reach_y_base = (-13.0 - (ball_r * 0.22).min(7.0)).clamp(-21.0, -12.0);
    let arm_back_x = 25.0 + push_b * 3.8;
    let arm_back_y = reach_y_base + push_b.abs() * 2.2;
    stroke_line_skia(
        pixmap,
        &paint,
        &leg_stroke,
        transform,
        (12.0, -16.0, arm_back_x, arm_back_y),
    );

    paint.set_color(dark_fur);
    let body_ts = Transform::from_scale(19.0, 11.2)
        .post_translate(-1.0, -18.0)
        .post_concat(transform);
    if let Some(unit) = PathBuilder::from_circle(0.0, 0.0, 1.0) {
        pixmap.fill_path(&unit, &paint, FillRule::Winding, body_ts, None);
    }

    stroke_line_skia(
        pixmap,
        &paint,
        &leg_stroke,
        transform,
        (-11.0, -12.0, -11.0 + leg_swing, -2.0),
    );

    let arm_front_x = 25.5 + push_a * 4.2;
    let arm_front_y = reach_y_base + 2.5 - push_a * 2.4;
    stroke_line_skia(
        pixmap,
        &paint,
        &leg_stroke,
        transform,
        (11.0, -15.0, arm_front_x, arm_front_y),
    );

    paint.set_color(white);
    for (px, py) in [
        (-11.0 + leg_swing, -2.0),
        (arm_back_x, arm_back_y),
        (arm_front_x, arm_front_y),
    ] {
        if let Some(paw) = PathBuilder::from_circle(px, py, 2.8) {
            pixmap.fill_path(&paw, &paint, FillRule::Winding, transform, None);
        }
    }

    paint.set_color(dark_fur);
    if let Some(head) = PathBuilder::from_circle(17.5, -26.5, 10.5) {
        pixmap.fill_path(&head, &paint, FillRule::Winding, transform, None);
    }
    let mut ears_pb = PathBuilder::new();
    ears_pb.move_to(10.5, -33.5);
    ears_pb.line_to(12.5, -43.5);
    ears_pb.line_to(18.5, -35.5);
    ears_pb.close();
    ears_pb.move_to(18.5, -35.5);
    ears_pb.line_to(24.5, -43.5);
    ears_pb.line_to(26.0, -32.5);
    ears_pb.close();
    if let Some(ears) = ears_pb.finish() {
        pixmap.fill_path(&ears, &paint, FillRule::Winding, transform, None);
    }

    paint.set_color(scarf);
    let scarf_stroke = Stroke {
        width: 4.2,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    stroke_line_skia(
        pixmap,
        &paint,
        &scarf_stroke,
        transform,
        (10.5, -19.5, 21.5, -18.5),
    );
    stroke_line_skia(
        pixmap,
        &paint,
        &scarf_stroke,
        transform,
        (12.5, -19.0, 5.5 - tail_sway * 2.2, -13.0),
    );

    paint.set_color(Color::from_rgba8(255, 214, 82, 250));
    if let Some(eye) = PathBuilder::from_circle(22.0, -27.2, 2.1) {
        pixmap.fill_path(&eye, &paint, FillRule::Winding, transform, None);
    }
}

fn stroke_line_skia(
    pixmap: &mut PixmapMut,
    paint: &Paint,
    stroke: &Stroke,
    transform: Transform,
    coords: (f32, f32, f32, f32),
) {
    let mut pb = PathBuilder::new();
    pb.move_to(coords.0, coords.1);
    pb.line_to(coords.2, coords.3);
    if let Some(path) = pb.finish() {
        pixmap.stroke_path(&path, paint, stroke, transform, None);
    }
}

fn draw_heightmap_skia(
    pixmap: &mut PixmapMut,
    paint: &mut Paint,
    map: &HeightMap,
    offset_x: f32,
    baseline_y: f32,
    rgba: (f32, f32, f32, f32),
) {
    if !map.has_snow() {
        return;
    }
    let (r, g, b, base_opacity) = rgba;
    let bins = map.bins();
    let total_width = (bins.len() as f32) * BIN_WIDTH;

    let body_alpha = (0.78 * base_opacity + 0.14).clamp(0.28, 0.96);
    let Some(body_color) = Color::from_rgba(r * 0.93, g * 0.96, b, body_alpha) else {
        return;
    };
    paint.set_color(body_color);

    let mut pb = PathBuilder::new();
    pb.move_to(offset_x, baseline_y);
    for (idx, &h) in bins.iter().enumerate() {
        pb.line_to(offset_x + (idx as f32) * BIN_WIDTH, baseline_y - h);
    }
    pb.line_to(offset_x + total_width, baseline_y);
    pb.close();

    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
    }

    let crest_alpha = (0.92 * base_opacity + 0.16).clamp(0.45, 1.0);
    if let Some(crest_color) = Color::from_rgba(1.0, 1.0, 1.0, crest_alpha) {
        paint.set_color(crest_color);
        let mut crest_pb = PathBuilder::new();
        let mut drawing = false;
        for (idx, &h) in bins.iter().enumerate() {
            let x = offset_x + (idx as f32) * BIN_WIDTH;
            let y = baseline_y - h;
            if h > 0.6 {
                if !drawing {
                    crest_pb.move_to(x, y);
                    drawing = true;
                } else {
                    crest_pb.line_to(x, y);
                }
            } else {
                drawing = false;
            }
        }
        let stroke = Stroke {
            width: 2.0,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        if let Some(crest_path) = crest_pb.finish() {
            pixmap.stroke_path(&crest_path, paint, &stroke, Transform::identity(), None);
        }
    }
}
