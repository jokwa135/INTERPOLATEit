use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FpsPreset {
    Off,
    Cinema48,
    Smooth60,
    Ultra120,
    DisplaySync,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EngineMode {
    Motion,
    RifeFast,
    RifeBalanced,
    RifeQuality,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpscaleMode {
    Off,
    Vs15x,
    Vs2x,
    Vs4x,
    GpuSharp,
    Sharp,
    RavuLite,
    RavuZoom,
}

impl UpscaleMode {
    pub fn output_scale(self) -> f32 {
        match self {
            UpscaleMode::Vs15x => 1.5,
            UpscaleMode::Vs2x => 2.0,
            UpscaleMode::Vs4x => 4.0,
            _ => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum HwDecodeMode {
    AutoSafe,
    D3d11vaCopy,
    NvdecCopy,
    Off,
}

impl HwDecodeMode {
    pub fn mpv_value(self) -> &'static str {
        match self {
            HwDecodeMode::AutoSafe => "auto-safe",
            HwDecodeMode::D3d11vaCopy => "d3d11va-copy",
            HwDecodeMode::NvdecCopy => "nvdec-copy",
            HwDecodeMode::Off => "no",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AudioSyncMode {
    Audio,
    DisplayResample,
    DisplayDrop,
}

impl AudioSyncMode {
    pub fn mpv_value(self) -> &'static str {
        match self {
            AudioSyncMode::Audio => "audio",
            AudioSyncMode::DisplayResample => "display-resample",
            AudioSyncMode::DisplayDrop => "display-vdrop",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PlayerPreference {
    Auto,
    Mpv,
    MpcHc,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ShaderCategory {
    Upscale,
    Sharpen,
    Deband,
    Denoise,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderEntry {
    pub id: String,
    pub name: String,
    pub category: ShaderCategory,
    pub enabled: bool,
    pub order: u32,
    pub strength: u8,
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub preset: FpsPreset,
    pub custom_fps: u32,
    pub engine: EngineMode,
    pub upscale: UpscaleMode,
    pub smoothness: u8,
    pub artifact_masking: u8,
    pub scene_change: u8,
    pub threads: u8,
    pub gpu_accel: bool,
    pub hw_decode: HwDecodeMode,
    pub audio_sync: AudioSyncMode,
    pub deband: bool,
    pub player: PlayerPreference,
    pub theme: ThemeMode,
    pub shaders: Vec<ShaderEntry>,
    pub custom_runtime_dir: Option<String>,
    pub export_output_dir: Option<String>,
    pub last_media: Option<String>,
    pub recent_media: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: FpsPreset::Smooth60,
            custom_fps: 90,
            engine: EngineMode::Motion,
            upscale: UpscaleMode::Off,
            smoothness: 65,
            artifact_masking: 55,
            scene_change: 50,
            threads: 8,
            gpu_accel: true,
            hw_decode: HwDecodeMode::AutoSafe,
            audio_sync: AudioSyncMode::Audio,
            deband: false,
            player: PlayerPreference::Auto,
            theme: ThemeMode::Dark,
            shaders: default_shaders(),
            custom_runtime_dir: None,
            export_output_dir: None,
            last_media: None,
            recent_media: Vec::new(),
        }
    }
}

pub fn default_shaders() -> Vec<ShaderEntry> {
    vec![
        ShaderEntry {
            id: "ravu-lite".into(),
            name: "RAVU Lite".into(),
            category: ShaderCategory::Upscale,
            enabled: false,
            order: 0,
            strength: 70,
            file_name: Some("ravu-lite-ar-r3.hook".into()),
        },
        ShaderEntry {
            id: "ravu-zoom".into(),
            name: "RAVU Zoom".into(),
            category: ShaderCategory::Upscale,
            enabled: false,
            order: 1,
            strength: 85,
            file_name: Some("ravu-zoom-ar-r3.hook".into()),
        },
        ShaderEntry {
            id: "sharpen".into(),
            name: "Sharpen".into(),
            category: ShaderCategory::Sharpen,
            enabled: false,
            order: 2,
            strength: 40,
            file_name: None,
        },
        ShaderEntry {
            id: "deband".into(),
            name: "Deband".into(),
            category: ShaderCategory::Deband,
            enabled: false,
            order: 3,
            strength: 50,
            file_name: None,
        },
        ShaderEntry {
            id: "denoise".into(),
            name: "Denoise".into(),
            category: ShaderCategory::Denoise,
            enabled: false,
            order: 4,
            strength: 35,
            file_name: None,
        },
    ]
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.custom_fps = self.custom_fps.clamp(24, 360);
        self.smoothness = self.smoothness.min(100);
        self.artifact_masking = self.artifact_masking.min(100);
        self.scene_change = self.scene_change.min(100);
        self.threads = self.threads.clamp(1, 32);
        if self.shaders.is_empty() {
            self.shaders = default_shaders();
        }
        self.shaders.sort_by_key(|s| s.order);
        for (idx, shader) in self.shaders.iter_mut().enumerate() {
            shader.order = idx as u32;
            shader.strength = shader.strength.min(100);
        }
        if self.recent_media.len() > 12 {
            self.recent_media.truncate(12);
        }
    }

    pub fn resolved_target_fps(&self, display_hz: u32) -> Option<u32> {
        match self.preset {
            FpsPreset::Off => None,
            FpsPreset::Cinema48 => Some(48),
            FpsPreset::Smooth60 => Some(60),
            FpsPreset::Ultra120 => Some(120),
            FpsPreset::DisplaySync => Some(display_hz.clamp(24, 360)),
            FpsPreset::Custom => Some(self.custom_fps.clamp(24, 360)),
        }
    }

    pub fn preset_label(&self, display_hz: u32) -> String {
        match self.preset {
            FpsPreset::Off => "Off".into(),
            FpsPreset::Cinema48 => "48 FPS".into(),
            FpsPreset::Smooth60 => "60 FPS".into(),
            FpsPreset::Ultra120 => "120 FPS".into(),
            FpsPreset::DisplaySync => format!("{} FPS Sync", display_hz.clamp(24, 360)),
            FpsPreset::Custom => format!("{} FPS", self.custom_fps.clamp(24, 360)),
        }
    }

    pub fn record_recent_media(&mut self, media: &str) {
        let trimmed = media.trim();
        if trimmed.is_empty() {
            return;
        }
        self.last_media = Some(trimmed.to_string());
        self.recent_media.retain(|m| m != trimmed);
        self.recent_media.insert(0, trimmed.to_string());
        self.recent_media.truncate(12);
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("INTERPOLATEit");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("INTERPOLATEit");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("interpolateit");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("interpolateit");
        }
    }
    std::env::temp_dir().join("INTERPOLATEit")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = serde_json::from_str(&raw).unwrap_or_default();
    cfg.sanitize();
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let mut clean = cfg.clone();
    clean.sanitize();
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("create config dir: {e}"))?;
    let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("serialize config: {e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("write config: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_fps_resolution_matches_expected_targets() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.resolved_target_fps(144), Some(60));

        cfg.preset = FpsPreset::Off;
        assert_eq!(cfg.resolved_target_fps(144), None);

        cfg.preset = FpsPreset::Cinema48;
        assert_eq!(cfg.resolved_target_fps(144), Some(48));

        cfg.preset = FpsPreset::Ultra120;
        assert_eq!(cfg.resolved_target_fps(144), Some(120));

        cfg.preset = FpsPreset::DisplaySync;
        assert_eq!(cfg.resolved_target_fps(165), Some(165));

        cfg.preset = FpsPreset::Custom;
        cfg.custom_fps = 500;
        cfg.sanitize();
        assert_eq!(cfg.resolved_target_fps(144), Some(360));
    }

    #[test]
    fn config_roundtrip_and_sanitization() {
        let mut cfg = AppConfig {
            custom_fps: 10,
            threads: 99,
            smoothness: 150,
            shaders: Vec::new(),
            ..AppConfig::default()
        };
        cfg.record_recent_media("D:\\clip.mp4");
        cfg.sanitize();

        assert_eq!(cfg.custom_fps, 24);
        assert_eq!(cfg.threads, 32);
        assert_eq!(cfg.smoothness, 100);
        assert_eq!(cfg.shaders.len(), 5);
        assert_eq!(cfg.last_media.as_deref(), Some("D:\\clip.mp4"));

        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(cfg, parsed);
    }
}
