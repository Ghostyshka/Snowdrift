use crate::autostart;
use crate::config::{FlakeStyle, OverlayLayer, SharedState, SnowColor};
use crate::i18n::Language;
use gdk::RGBA;
use gtk::prelude::*;
use gtk::{
    Align, Box as GtkBox, Button, ColorButton, ComboBoxText, Grid, Label, Orientation, Scale,
    Separator, Switch, Window, WindowPosition, WindowType,
};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct SettingsWindowController {
    window: Rc<RefCell<Option<Window>>>,
}

impl SettingsWindowController {
    pub fn new() -> Self {
        Self {
            window: Rc::new(RefCell::new(None)),
        }
    }

    pub fn present(&self, state: SharedState) {
        if let Some(existing) = self.window.borrow().as_ref() {
            existing.present();
            return;
        }
        self.build_and_show(state, None);
    }

    fn build_and_show(&self, state: SharedState, pos: Option<(i32, i32)>) {
        let cfg = state.config();
        let tr = cfg.language.strings();

        let win = Window::new(WindowType::Toplevel);
        win.set_title(tr.settings_title);
        win.set_default_size(480, -1);
        win.set_resizable(false);
        if let Some((x, y)) = pos {
            win.move_(x, y);
        } else {
            win.set_position(WindowPosition::Center);
        }
        win.set_border_width(18);

        let root = GtkBox::new(Orientation::Vertical, 14);
        let grid = Grid::new();
        grid.set_row_spacing(10);
        grid.set_column_spacing(16);

        let mut row = 0;

        let lang_combo = ComboBoxText::new();
        lang_combo.append(Some(Language::En.id()), "English");
        lang_combo.append(Some(Language::Uk.id()), "Українська");
        lang_combo.set_active_id(Some(cfg.language.id()));
        attach_labeled(&grid, &mut row, tr.language, &lang_combo);

        let count_scale = add_slider_row(
            &grid,
            &mut row,
            tr.flake_count,
            SliderSpec::new(10.0, 1000.0, 10.0, cfg.flake_count as f64, 0),
        );
        let min_r_scale = add_slider_row(
            &grid,
            &mut row,
            tr.min_flake_size,
            SliderSpec::new(0.8, 10.0, 0.2, f64::from(cfg.min_radius), 1),
        );
        let max_r_scale = add_slider_row(
            &grid,
            &mut row,
            tr.max_flake_size,
            SliderSpec::new(1.5, 18.0, 0.2, f64::from(cfg.max_radius), 1),
        );
        let speed_scale = add_slider_row(
            &grid,
            &mut row,
            tr.fall_speed,
            SliderSpec::new(0.2, 3.5, 0.05, f64::from(cfg.fall_speed), 2),
        );
        let wind_scale = add_slider_row(
            &grid,
            &mut row,
            tr.wind_strength,
            SliderSpec::new(-2.5, 2.5, 0.05, f64::from(cfg.wind_strength), 2),
        );
        let opacity_scale = add_slider_row(
            &grid,
            &mut row,
            tr.opacity,
            SliderSpec::new(0.15, 1.0, 0.05, f64::from(cfg.opacity), 2),
        );
        let drift_scale = add_slider_row(
            &grid,
            &mut row,
            tr.max_drift_height,
            SliderSpec::new(12.0, 180.0, 2.0, f64::from(cfg.max_drift_height), 0),
        );
        let offset_scale = add_slider_row(
            &grid,
            &mut row,
            tr.bottom_offset_linux,
            SliderSpec::new(0.0, 120.0, 2.0, f64::from(cfg.bottom_offset), 0),
        );

        let style_combo = ComboBoxText::new();
        style_combo.append(Some("realistic"), tr.flake_shape_realistic);
        style_combo.append(Some("classic"), tr.flake_shape_classic);
        style_combo.set_active_id(Some(match cfg.flake_style {
            FlakeStyle::Realistic => "realistic",
            FlakeStyle::ClassicDots => "classic",
        }));
        attach_labeled(&grid, &mut row, tr.flake_shape, &style_combo);

        let color_btn =
            ColorButton::with_rgba(&RGBA::new(cfg.color.r, cfg.color.g, cfg.color.b, 1.0));
        color_btn.set_halign(Align::End);
        attach_labeled(&grid, &mut row, tr.snow_color, &color_btn);

        let layer_combo = ComboBoxText::new();
        layer_combo.append(Some("top"), tr.layer_top);
        layer_combo.append(Some("bottom"), tr.layer_bottom);
        layer_combo.set_active_id(Some(match cfg.layer {
            OverlayLayer::Top => "top",
            OverlayLayer::Bottom => "bottom",
        }));
        attach_labeled(&grid, &mut row, tr.overlay_layer, &layer_combo);

        let accum_switch = make_switch(cfg.accumulation_enabled);
        attach_labeled(&grid, &mut row, tr.accumulation, &accum_switch);

        let win_accum_switch = make_switch(cfg.window_accumulation_enabled);
        attach_labeled(&grid, &mut row, tr.window_accumulation, &win_accum_switch);

        let cat_switch = make_switch(cfg.cat_cleaner_enabled);
        attach_labeled(&grid, &mut row, tr.cat_cleaner, &cat_switch);

        let fullscreen_switch = make_switch(cfg.pause_on_fullscreen);
        attach_labeled(
            &grid,
            &mut row,
            tr.pause_fullscreen_linux,
            &fullscreen_switch,
        );

        let autostart_switch = make_switch(cfg.autostart);
        attach_labeled(&grid, &mut row, tr.autostart, &autostart_switch);

        root.pack_start(&grid, true, true, 0);
        root.pack_start(&Separator::new(Orientation::Horizontal), false, false, 4);

        let actions = GtkBox::new(Orientation::Horizontal, 8);
        let cat_btn = Button::with_label(tr.summon_cat);
        let clear_btn = Button::with_label(tr.clear_snow);
        let pause_btn = Button::with_label(if state.is_paused() {
            tr.resume
        } else {
            tr.pause
        });
        let quit_btn = Button::with_label(tr.quit);

        actions.pack_start(&cat_btn, true, true, 0);
        actions.pack_start(&clear_btn, true, true, 0);
        actions.pack_start(&pause_btn, true, true, 0);
        actions.pack_end(&quit_btn, false, false, 0);
        root.pack_start(&actions, false, false, 0);

        win.add(&root);

        {
            let st = state.clone();
            let ctrl = self.clone();
            let win_ref = win.clone();
            lang_combo.connect_changed(move |combo| {
                let Some(id) = combo.active_id() else {
                    return;
                };
                let next_lang = Language::from_id(id.as_str());
                if st.config().language == next_lang {
                    return;
                }
                st.update_config(|c| c.language = next_lang);
                let _ = st.save_config();
                let current_pos = win_ref.position();
                win_ref.close();
                ctrl.build_and_show(st.clone(), Some(current_pos));
            });
        }

        bind_scale(&count_scale, &state, |c, v| {
            c.flake_count = v.round() as usize
        });
        bind_scale(&min_r_scale, &state, |c, v| {
            c.min_radius = v as f32;
            if c.max_radius < c.min_radius {
                c.max_radius = c.min_radius;
            }
        });
        bind_scale(&max_r_scale, &state, |c, v| {
            c.max_radius = v as f32;
            if c.min_radius > c.max_radius {
                c.min_radius = c.max_radius;
            }
        });
        bind_scale(&speed_scale, &state, |c, v| c.fall_speed = v as f32);
        bind_scale(&wind_scale, &state, |c, v| c.wind_strength = v as f32);
        bind_scale(&opacity_scale, &state, |c, v| c.opacity = v as f32);
        bind_scale(&drift_scale, &state, |c, v| c.max_drift_height = v as f32);
        bind_scale(&offset_scale, &state, |c, v| c.bottom_offset = v as f32);

        {
            let st = state.clone();
            style_combo.connect_changed(move |combo| {
                if let Some(id) = combo.active_id() {
                    let style = if id == "classic" {
                        FlakeStyle::ClassicDots
                    } else {
                        FlakeStyle::Realistic
                    };
                    st.update_config(|c| c.flake_style = style);
                    let _ = st.save_config();
                }
            });
        }

        {
            let st = state.clone();
            color_btn.connect_color_set(move |btn| {
                let rgba = btn.rgba();
                st.update_config(|c| {
                    c.color = SnowColor {
                        r: rgba.red(),
                        g: rgba.green(),
                        b: rgba.blue(),
                    };
                });
                let _ = st.save_config();
            });
        }

        {
            let st = state.clone();
            layer_combo.connect_changed(move |combo| {
                if let Some(id) = combo.active_id() {
                    let layer = if id == "bottom" {
                        OverlayLayer::Bottom
                    } else {
                        OverlayLayer::Top
                    };
                    st.update_config(|c| c.layer = layer);
                    let _ = st.save_config();
                }
            });
        }

        bind_switch(&accum_switch, &state, |c, active| {
            c.accumulation_enabled = active
        });
        bind_switch(&win_accum_switch, &state, |c, active| {
            c.window_accumulation_enabled = active;
        });
        bind_switch(&cat_switch, &state, |c, active| {
            c.cat_cleaner_enabled = active;
        });
        bind_switch(&fullscreen_switch, &state, |c, active| {
            c.pause_on_fullscreen = active;
        });

        {
            let st = state.clone();
            autostart_switch.connect_state_set(move |_, active| {
                st.update_config(|c| c.autostart = active);
                let _ = autostart::set_autostart(active);
                let _ = st.save_config();
                glib::Propagation::Proceed
            });
        }

        {
            let st = state.clone();
            cat_btn.connect_clicked(move |_| {
                st.summon_cat();
            });
        }

        {
            let st = state.clone();
            clear_btn.connect_clicked(move |_| {
                st.request_clear_snow();
            });
        }

        {
            let st = state.clone();
            pause_btn.connect_clicked(move |btn| {
                let paused = st.toggle_pause();
                let labels = st.config().language.strings();
                btn.set_label(if paused { labels.resume } else { labels.pause });
            });
        }

        quit_btn.connect_clicked(|_| {
            gtk::main_quit();
        });

        let slot = Rc::clone(&self.window);
        win.connect_destroy(move |destroyed| {
            let mut guard = slot.borrow_mut();
            if guard.as_ref().is_some_and(|w| w == destroyed) {
                *guard = None;
            }
        });

        win.show_all();
        *self.window.borrow_mut() = Some(win);
    }
}

struct SliderSpec {
    min: f64,
    max: f64,
    step: f64,
    initial: f64,
    digits: i32,
}

impl SliderSpec {
    fn new(min: f64, max: f64, step: f64, initial: f64, digits: i32) -> Self {
        Self {
            min,
            max,
            step,
            initial,
            digits,
        }
    }
}

fn add_slider_row(grid: &Grid, row: &mut i32, title: &str, spec: SliderSpec) -> Scale {
    let scale = Scale::with_range(Orientation::Horizontal, spec.min, spec.max, spec.step);
    scale.set_digits(spec.digits);
    scale.set_value(spec.initial);
    scale.set_hexpand(true);
    scale.set_size_request(210, -1);
    attach_labeled(grid, row, title, &scale);
    scale
}

fn make_switch(active: bool) -> Switch {
    let sw = Switch::new();
    sw.set_active(active);
    sw.set_halign(Align::End);
    sw
}

fn attach_labeled<W: IsA<gtk::Widget>>(grid: &Grid, row: &mut i32, title: &str, widget: &W) {
    let label = Label::new(Some(title));
    label.set_halign(Align::Start);
    grid.attach(&label, 0, *row, 1, 1);
    grid.attach(widget, 1, *row, 1, 1);
    *row += 1;
}

fn bind_scale<F>(scale: &Scale, state: &SharedState, apply: F)
where
    F: Fn(&mut crate::config::Config, f64) + 'static,
{
    let st = state.clone();
    scale.connect_value_changed(move |s| {
        let val = s.value();
        st.update_config(|c| apply(c, val));
        let _ = st.save_config();
    });
}

fn bind_switch<F>(sw: &Switch, state: &SharedState, apply: F)
where
    F: Fn(&mut crate::config::Config, bool) + 'static,
{
    let st = state.clone();
    sw.connect_state_set(move |_, active| {
        st.update_config(|c| apply(c, active));
        let _ = st.save_config();
        glib::Propagation::Proceed
    });
}
