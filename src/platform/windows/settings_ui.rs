use crate::autostart;
use crate::config::{Config, FlakeStyle, OverlayLayer, SnowColor};
use crate::i18n::Language;
use eframe::egui;

pub fn run_settings_modal() {
    let initial = Config::load();
    let title = initial.language.strings().settings_title;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([460.0, 590.0])
            .with_resizable(false),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Snowdrift Settings",
        options,
        Box::new(|_cc| Ok(Box::new(SettingsApp::new()))),
    );
}

struct SettingsApp {
    config: Config,
}

impl SettingsApp {
    fn new() -> Self {
        Self {
            config: Config::load(),
        }
    }

    fn persist(&mut self) {
        self.config = self.config.clone().sanitized();
        let _ = self.config.save();
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let tr = self.config.language.strings();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(tr.settings_title);
            ui.add_space(8.0);

            let mut changed = false;

            egui::Grid::new("snowdrift_settings_grid")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(tr.language);
                    let prev_lang = self.config.language;
                    egui::ComboBox::from_id_salt("language_combo")
                        .selected_text(match self.config.language {
                            Language::En => "English",
                            Language::Uk => "Українська",
                        })
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.language,
                                    Language::En,
                                    "English",
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.language,
                                    Language::Uk,
                                    "Українська",
                                )
                                .changed();
                        });
                    if self.config.language != prev_lang {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                            self.config.language.strings().settings_title.to_string(),
                        ));
                    }
                    ui.end_row();

                    ui.label(tr.flake_count);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.config.flake_count, 10..=1000))
                        .changed();
                    ui.end_row();

                    ui.label(tr.min_flake_size);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.config.min_radius, 0.8..=10.0))
                        .changed();
                    ui.end_row();

                    ui.label(tr.max_flake_size);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.config.max_radius, 1.5..=18.0))
                        .changed();
                    ui.end_row();

                    ui.label(tr.fall_speed);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.config.fall_speed, 0.2..=3.5))
                        .changed();
                    ui.end_row();

                    ui.label(tr.wind_strength);
                    changed |= ui
                        .add(egui::Slider::new(
                            &mut self.config.wind_strength,
                            -2.5..=2.5,
                        ))
                        .changed();
                    ui.end_row();

                    ui.label(tr.opacity);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.config.opacity, 0.15..=1.0))
                        .changed();
                    ui.end_row();

                    ui.label(tr.max_drift_height);
                    changed |= ui
                        .add(egui::Slider::new(
                            &mut self.config.max_drift_height,
                            12.0..=180.0,
                        ))
                        .changed();
                    ui.end_row();

                    ui.label(tr.bottom_offset_windows);
                    changed |= ui
                        .add(egui::Slider::new(
                            &mut self.config.bottom_offset,
                            0.0..=120.0,
                        ))
                        .changed();
                    ui.end_row();

                    ui.label(tr.flake_shape);
                    egui::ComboBox::from_id_salt("flake_style_combo")
                        .selected_text(match self.config.flake_style {
                            FlakeStyle::Realistic => tr.flake_shape_realistic,
                            FlakeStyle::ClassicDots => tr.flake_shape_classic,
                        })
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.flake_style,
                                    FlakeStyle::Realistic,
                                    tr.flake_shape_realistic,
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.flake_style,
                                    FlakeStyle::ClassicDots,
                                    tr.flake_shape_classic,
                                )
                                .changed();
                        });
                    ui.end_row();

                    ui.label(tr.snow_color);
                    let mut rgb = [
                        self.config.color.r as f32,
                        self.config.color.g as f32,
                        self.config.color.b as f32,
                    ];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        self.config.color = SnowColor {
                            r: f64::from(rgb[0]),
                            g: f64::from(rgb[1]),
                            b: f64::from(rgb[2]),
                        };
                        changed = true;
                    }
                    ui.end_row();

                    ui.label(tr.overlay_layer);
                    egui::ComboBox::from_id_salt("overlay_layer_combo")
                        .selected_text(match self.config.layer {
                            OverlayLayer::Top => tr.layer_top,
                            OverlayLayer::Bottom => tr.layer_bottom,
                        })
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.layer,
                                    OverlayLayer::Top,
                                    tr.layer_top,
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.layer,
                                    OverlayLayer::Bottom,
                                    tr.layer_bottom,
                                )
                                .changed();
                        });
                    ui.end_row();

                    ui.label(tr.accumulation);
                    changed |= ui
                        .checkbox(&mut self.config.accumulation_enabled, "")
                        .changed();
                    ui.end_row();

                    ui.label(tr.window_accumulation);
                    changed |= ui
                        .checkbox(&mut self.config.window_accumulation_enabled, "")
                        .changed();
                    ui.end_row();

                    ui.label(tr.cat_cleaner);
                    changed |= ui
                        .checkbox(&mut self.config.cat_cleaner_enabled, "")
                        .changed();
                    ui.end_row();

                    ui.label(tr.pause_fullscreen_windows);
                    changed |= ui
                        .checkbox(&mut self.config.pause_on_fullscreen, "")
                        .changed();
                    ui.end_row();

                    ui.label(tr.autostart);
                    if ui.checkbox(&mut self.config.autostart, "").changed() {
                        let _ = autostart::set_autostart(self.config.autostart);
                        changed = true;
                    }
                    ui.end_row();
                });

            if changed {
                if self.config.max_radius < self.config.min_radius {
                    self.config.max_radius = self.config.min_radius;
                }
                self.persist();
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(tr.live_hint);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.close).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });
    }
}
