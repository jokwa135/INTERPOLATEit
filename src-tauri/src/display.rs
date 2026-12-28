use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub refresh_hz: u32,
    pub width: u32,
    pub height: u32,
    pub label: String,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            refresh_hz: 60,
            width: 1920,
            height: 1080,
            label: "Primary Display".into(),
        }
    }
}

#[cfg(windows)]
pub fn detect_primary_display() -> DisplayInfo {
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };

    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;

    let ok = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
    if !ok {
        return DisplayInfo::default();
    }

    let refresh_hz = if mode.dmDisplayFrequency > 1 && mode.dmDisplayFrequency <= 1000 {
        mode.dmDisplayFrequency
    } else {
        60
    };
    let width = if mode.dmPelsWidth > 0 {
        mode.dmPelsWidth
    } else {
        1920
    };
    let height = if mode.dmPelsHeight > 0 {
        mode.dmPelsHeight
    } else {
        1080
    };

    DisplayInfo {
        refresh_hz,
        width,
        height,
        label: format!("{width}×{height} @ {refresh_hz}Hz"),
    }
}

#[cfg(not(windows))]
pub fn detect_primary_display() -> DisplayInfo {
    DisplayInfo {
        refresh_hz: 60,
        width: 1920,
        height: 1080,
        label: "1920×1080 @ 60Hz".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_display_returns_sane_refresh_rate() {
        let info = detect_primary_display();
        assert!(info.refresh_hz >= 24 && info.refresh_hz <= 1000);
        assert!(info.width >= 320);
        assert!(info.height >= 240);
        assert!(!info.label.is_empty());
    }
}
