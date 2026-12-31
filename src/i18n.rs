use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    En,
    Uk,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Strings {
    pub settings_title: &'static str,
    pub language: &'static str,
    pub flake_count: &'static str,
    pub min_flake_size: &'static str,
    pub max_flake_size: &'static str,
    pub fall_speed: &'static str,
    pub wind_strength: &'static str,
    pub opacity: &'static str,
    pub max_drift_height: &'static str,
    pub bottom_offset_linux: &'static str,
    pub bottom_offset_windows: &'static str,
    pub flake_shape: &'static str,
    pub flake_shape_realistic: &'static str,
    pub flake_shape_classic: &'static str,
    pub snow_color: &'static str,
    pub overlay_layer: &'static str,
    pub layer_top: &'static str,
    pub layer_bottom: &'static str,
    pub accumulation: &'static str,
    pub window_accumulation: &'static str,
    pub cat_cleaner: &'static str,
    pub pause_fullscreen_linux: &'static str,
    pub pause_fullscreen_windows: &'static str,
    pub autostart: &'static str,
    pub summon_cat: &'static str,
    pub clear_snow: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub quit: &'static str,
    pub close: &'static str,
    pub live_hint: &'static str,
    pub tray_settings: &'static str,
    pub tray_pause: &'static str,
    pub tray_resume: &'static str,
    pub tray_summon_cat: &'static str,
    pub tray_clear_snow: &'static str,
    pub tray_quit: &'static str,
}

const EN: Strings = Strings {
    settings_title: "Snowdrift Settings",
    language: "Language",
    flake_count: "Snowflake Count",
    min_flake_size: "Min Flake Size",
    max_flake_size: "Max Flake Size",
    fall_speed: "Fall Speed",
    wind_strength: "Wind Strength",
    opacity: "Opacity",
    max_drift_height: "Max Snowdrift Height (px)",
    bottom_offset_linux: "Bottom Panel Offset (px)",
    bottom_offset_windows: "Bottom Taskbar Offset (px)",
    flake_shape: "Snowflake Shape",
    flake_shape_realistic: "Realistic Snow Crystals",
    flake_shape_classic: "Classic Soft Dots",
    snow_color: "Snow Color",
    overlay_layer: "Overlay Layer",
    layer_top: "Always on Top (Click-Through)",
    layer_bottom: "Desktop Background (Behind Windows)",
    accumulation: "Snowdrift Accumulation",
    window_accumulation: "Accumulate on Open Windows",
    cat_cleaner: "Snow-Sweeping Cat (at 50% drift)",
    pause_fullscreen_linux: "Pause on Fullscreen Apps",
    pause_fullscreen_windows: "Pause on Fullscreen Games",
    autostart: "Launch at Login",
    summon_cat: "Summon Cat",
    clear_snow: "Clear Snow",
    pause: "Pause",
    resume: "Resume",
    quit: "Quit",
    close: "Close",
    live_hint: "Changes apply live to the desktop snowfall.",
    tray_settings: "Settings...",
    tray_pause: "Pause Snowfall",
    tray_resume: "Resume Snowfall",
    tray_summon_cat: "Summon Snow Cat",
    tray_clear_snow: "Clear Accumulated Snow",
    tray_quit: "Quit Snowdrift",
};

const UK: Strings = Strings {
    settings_title: "Налаштування Snowdrift",
    language: "Мова / Language",
    flake_count: "Кількість сніжинок",
    min_flake_size: "Мін. розмір сніжинки",
    max_flake_size: "Макс. розмір сніжинки",
    fall_speed: "Швидкість падіння",
    wind_strength: "Сила вітру",
    opacity: "Прозорість",
    max_drift_height: "Макс. висота кучугур (px)",
    bottom_offset_linux: "Відступ нижньої панелі (px)",
    bottom_offset_windows: "Відступ панелі завдань (px)",
    flake_shape: "Форма сніжинок",
    flake_shape_realistic: "Реалістичні кристали",
    flake_shape_classic: "Класичні м'які точки",
    snow_color: "Колір снігу",
    overlay_layer: "Шар оверлею",
    layer_top: "Поверх усіх вікон (крізний)",
    layer_bottom: "Фон робочого столу (за вікнами)",
    accumulation: "Накопичення кучугур",
    window_accumulation: "Накопичення на вікнах",
    cat_cleaner: "Котик-прибиральник (при 50%)",
    pause_fullscreen_linux: "Пауза в повноекранних вікнах",
    pause_fullscreen_windows: "Пауза в повноекранних іграх",
    autostart: "Автозапуск при вході",
    summon_cat: "Покликати котика",
    clear_snow: "Прибрати сніг",
    pause: "Пауза",
    resume: "Продовжити",
    quit: "Вихід",
    close: "Закрити",
    live_hint: "Зміни застосовуються миттєво.",
    tray_settings: "Налаштування...",
    tray_pause: "Призупинити снігопад",
    tray_resume: "Відновити снігопад",
    tray_summon_cat: "Покликати котика",
    tray_clear_snow: "Прибрати накопичений сніг",
    tray_quit: "Вийти з Snowdrift",
};

impl Language {
    pub fn strings(self) -> &'static Strings {
        match self {
            Self::En => &EN,
            Self::Uk => &UK,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Uk => "uk",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "uk" => Self::Uk,
            _ => Self::En,
        }
    }
}
