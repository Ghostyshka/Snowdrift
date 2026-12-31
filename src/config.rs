use crate::i18n::Language;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayLayer {
    Bottom,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlakeStyle {
    Realistic,
    ClassicDots,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnowColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Default for SnowColor {
    fn default() -> Self {
        Self {
            r: 0.96,
            g: 0.98,
            b: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub language: Language,
    pub flake_count: usize,
    pub min_radius: f32,
    pub max_radius: f32,
    pub fall_speed: f32,
    pub wind_strength: f32,
    pub opacity: f32,
    pub color: SnowColor,
    pub flake_style: FlakeStyle,
    pub accumulation_enabled: bool,
    pub window_accumulation_enabled: bool,
    pub cat_cleaner_enabled: bool,
    pub max_drift_height: f32,
    pub bottom_offset: f32,
    pub pause_on_fullscreen: bool,
    pub autostart: bool,
    pub layer: OverlayLayer,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::default(),
            flake_count: 140,
            min_radius: 2.2,
            max_radius: 6.5,
            fall_speed: 1.0,
            wind_strength: 0.35,
            opacity: 0.85,
            color: SnowColor::default(),
            flake_style: FlakeStyle::Realistic,
            accumulation_enabled: true,
            window_accumulation_enabled: true,
            cat_cleaner_enabled: true,
            max_drift_height: 56.0,
            bottom_offset: 0.0,
            pause_on_fullscreen: true,
            autostart: false,
            layer: OverlayLayer::Top,
        }
    }
}

impl Config {
    pub fn sanitized(mut self) -> Self {
        self.flake_count = self.flake_count.clamp(10, 1500);
        self.min_radius = self.min_radius.clamp(0.5, 14.0);
        self.max_radius = self.max_radius.clamp(self.min_radius, 22.0);
        self.fall_speed = self.fall_speed.clamp(0.1, 5.0);
        self.wind_strength = self.wind_strength.clamp(-3.0, 3.0);
        self.opacity = self.opacity.clamp(0.1, 1.0);
        self.color.r = self.color.r.clamp(0.0, 1.0);
        self.color.g = self.color.g.clamp(0.0, 1.0);
        self.color.b = self.color.b.clamp(0.0, 1.0);
        self.max_drift_height = self.max_drift_height.clamp(8.0, 240.0);
        self.bottom_offset = self.bottom_offset.clamp(0.0, 200.0);
        self
    }

    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("io", "github.Ghostyshka", "Snowdrift")
            .map(|dirs| dirs.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str::<Self>(&raw)
                .map(Self::sanitized)
                .unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(&self.clone().sanitized())
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        fs::write(path, serialized)
    }
}

#[derive(Clone)]
pub struct SharedState {
    config: Arc<RwLock<Config>>,
    paused: Arc<RwLock<bool>>,
    generation: Arc<RwLock<u64>>,
    clear_counter: Arc<RwLock<u64>>,
    cat_counter: Arc<RwLock<u64>>,
}

impl SharedState {
    pub fn new(config: Config) -> Self {
        Self {
            config: Arc::new(RwLock::new(config.sanitized())),
            paused: Arc::new(RwLock::new(false)),
            generation: Arc::new(RwLock::new(1)),
            clear_counter: Arc::new(RwLock::new(0)),
            cat_counter: Arc::new(RwLock::new(0)),
        }
    }

    pub fn config(&self) -> Config {
        self.config.read().expect("config lock poisoned").clone()
    }

    pub fn update_config<F>(&self, mutate: F)
    where
        F: FnOnce(&mut Config),
    {
        let mut cfg = self.config.write().expect("config lock poisoned");
        mutate(&mut cfg);
        *cfg = cfg.clone().sanitized();
        let mut generation = self.generation.write().expect("generation lock poisoned");
        *generation = generation.wrapping_add(1);
    }

    pub fn save_config(&self) -> io::Result<()> {
        self.config().save()
    }

    pub fn generation(&self) -> u64 {
        *self.generation.read().expect("generation lock poisoned")
    }

    pub fn is_paused(&self) -> bool {
        *self.paused.read().expect("paused lock poisoned")
    }

    pub fn toggle_pause(&self) -> bool {
        let mut paused = self.paused.write().expect("paused lock poisoned");
        *paused = !*paused;
        *paused
    }

    pub fn request_clear_snow(&self) {
        let mut counter = self.clear_counter.write().expect("clear lock poisoned");
        *counter = counter.wrapping_add(1);
    }

    pub fn clear_counter(&self) -> u64 {
        *self.clear_counter.read().expect("clear lock poisoned")
    }

    pub fn summon_cat(&self) {
        let mut counter = self.cat_counter.write().expect("cat lock poisoned");
        *counter = counter.wrapping_add(1);
    }

    pub fn cat_counter(&self) -> u64 {
        *self.cat_counter.read().expect("cat lock poisoned")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    OpenSettings,
    TogglePause,
    SummonCat,
    ClearSnow,
    Quit,
}
