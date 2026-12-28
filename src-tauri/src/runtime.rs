use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolAvailability {
    pub available: bool,
    pub path: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredShader {
    pub file_name: String,
    pub full_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeDiagnostics {
    pub runtime_root: String,
    pub mpv: ToolAvailability,
    pub mpc_hc: ToolAvailability,
    pub vspipe: ToolAvailability,
    pub vapoursynth: ToolAvailability,
    pub mvtools: ToolAvailability,
    pub rife: ToolAvailability,
    pub ffmpeg: ToolAvailability,
    pub ffprobe: ToolAvailability,
    pub shaders_dir: Option<String>,
    pub discovered_shaders: Vec<DiscoveredShader>,
    pub vs_filter_ax: Option<String>,
    pub vsscript_dll: Option<String>,
    pub mpv64_dir: Option<String>,
    pub plugins64_dir: Option<String>,
    pub rife_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbe {
    pub path: String,
    pub file_name: String,
    pub is_url: bool,
    pub source_fps: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<f64>,
    pub codec: Option<String>,
}

pub fn is_url(input: &str) -> bool {
    let lower = input.trim().to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("rtsp://")
        || lower.starts_with("rtmp://")
        || lower.starts_with("mms://")
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn candidate_roots(custom_runtime_dir: Option<&str>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(custom) = custom_runtime_dir {
        let p = PathBuf::from(custom.trim());
        if !custom.trim().is_empty() && p.exists() {
            roots.push(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            // When running target/debug or target/release inside src-tauri/target/..., walk up.
            for ancestor in dir.ancestors().take(5) {
                roots.push(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            roots.push(parent.to_path_buf());
        }
    }
    roots
}

fn resolve_runtime_root(custom_runtime_dir: Option<&str>) -> PathBuf {
    let roots = candidate_roots(custom_runtime_dir);
    for root in &roots {
        if root.join("runtime").is_dir() || root.join("mpv64").is_dir() {
            return root.clone();
        }
    }
    roots
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("."))
}

fn first_existing(paths: &[PathBuf]) -> Option<PathBuf> {
    paths.iter().find(|p| p.is_file()).cloned()
}

pub fn discover_runtime(custom_runtime_dir: Option<&str>) -> RuntimeDiagnostics {
    let root = resolve_runtime_root(custom_runtime_dir);
    let runtime_dir = if root.join("runtime").is_dir() {
        root.join("runtime")
    } else {
        root.clone()
    };

    let mpv64_dir = runtime_dir.join("mpv64");
    let plugins64_dir = runtime_dir.join("plugins64");
    let rife_dir = runtime_dir.join("rife");
    let shaders_dir = root.join("shaders");

    // MPV discovery
    let mut mpv_candidates = Vec::new();
    #[cfg(windows)]
    {
        mpv_candidates.push(mpv64_dir.join("mpv.exe"));
        mpv_candidates.push(PathBuf::from(r"C:\Program Files\MPV Player\mpv.exe"));
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            mpv_candidates.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("mpv.net")
                    .join("mpvnet.exe"),
            );
        }
    }
    #[cfg(not(windows))]
    {
        mpv_candidates.push(mpv64_dir.join("mpv"));
        mpv_candidates.push(PathBuf::from("/usr/bin/mpv"));
        mpv_candidates.push(PathBuf::from("/opt/homebrew/bin/mpv"));
        mpv_candidates.push(PathBuf::from("/usr/local/bin/mpv"));
    }

    let mpv_path = first_existing(&mpv_candidates).or_else(|| {
        #[cfg(windows)]
        {
            find_on_path(&["mpv.exe", "mpvnet.exe"])
        }
        #[cfg(not(windows))]
        {
            find_on_path(&["mpv"])
        }
    });

    // MPC-HC / MPC-BE discovery (Windows DirectShow filter support preserved from legacy app)
    let mpc_path = {
        #[cfg(windows)]
        {
            let mpc_candidates = vec![
                PathBuf::from(r"C:\Program Files (x86)\K-Lite Codec Pack\MPC-HC64\mpc-hc64.exe"),
                PathBuf::from(r"C:\Program Files\MPC-HC\mpc-hc64.exe"),
                PathBuf::from(r"C:\Program Files\MPC-BE x64\mpc-be64.exe"),
            ];
            first_existing(&mpc_candidates).or_else(|| find_on_path(&["mpc-hc64.exe", "mpc-be64.exe"]))
        }
        #[cfg(not(windows))]
        {
            None::<PathBuf>
        }
    };

    // VSPipe discovery
    let vspipe_path = {
        #[cfg(windows)]
        {
            first_existing(&[mpv64_dir.join("VSPipe.exe")])
                .or_else(|| find_on_path(&["VSPipe.exe", "vspipe.exe"]))
        }
        #[cfg(not(windows))]
        {
            find_on_path(&["vspipe"])
        }
    };

    // VapourSynth DLL & Filter
    #[cfg(windows)]
    let vsscript_dll = {
        let p = mpv64_dir.join("VSScript.dll");
        p.is_file().then_some(p)
    };
    #[cfg(not(windows))]
    let vsscript_dll: Option<PathBuf> = None;

    #[cfg(windows)]
    let vs_filter_ax = {
        let p = mpv64_dir.join("vapoursynth_filter_64.ax");
        p.is_file().then_some(p)
    };
    #[cfg(not(windows))]
    let vs_filter_ax: Option<PathBuf> = None;

    let vs_core_path = {
        #[cfg(windows)]
        {
            let dll = mpv64_dir.join("vapoursynth.dll");
            if dll.is_file() {
                Some(dll)
            } else {
                vsscript_dll.clone()
            }
        }
        #[cfg(not(windows))]
        {
            vspipe_path.clone()
        }
    };

    // MVTools motion plugin
    let mvtools_path = {
        #[cfg(windows)]
        {
            let p = plugins64_dir.join("libmvtools.dll");
            p.is_file().then_some(p)
        }
        #[cfg(not(windows))]
        {
            first_existing(&[
                plugins64_dir.join("libmvtools.so"),
                PathBuf::from("/usr/lib/vapoursynth/libmvtools.so"),
                PathBuf::from("/usr/local/lib/vapoursynth/libmvtools.dylib"),
            ])
        }
    };

    // RIFE TensorRT plugin
    let rife_path = first_existing(&[
        rife_dir.join("vstrt.dll"),
        rife_dir.join("rife_vs.dll"),
        rife_dir.join("libvstrt.so"),
    ]);

    // FFmpeg & FFprobe
    let ffmpeg_path = {
        #[cfg(windows)]
        {
            first_existing(&[mpv64_dir.join("ffmpeg.exe"), runtime_dir.join("ffmpeg.exe")])
                .or_else(|| find_on_path(&["ffmpeg.exe"]))
        }
        #[cfg(not(windows))]
        {
            find_on_path(&["ffmpeg"])
        }
    };
    let ffprobe_path = {
        #[cfg(windows)]
        {
            first_existing(&[mpv64_dir.join("ffprobe.exe"), runtime_dir.join("ffprobe.exe")])
                .or_else(|| find_on_path(&["ffprobe.exe"]))
        }
        #[cfg(not(windows))]
        {
            find_on_path(&["ffprobe"])
        }
    };

    // Discover GLSL / hook shaders
    let mut discovered_shaders = Vec::new();
    if shaders_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&shaders_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_lowercase())
                        .unwrap_or_default();
                    if ext == "glsl" || ext == "hook" {
                        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        discovered_shaders.push(DiscoveredShader {
                            file_name: entry.file_name().to_string_lossy().to_string(),
                            full_path: p.to_string_lossy().to_string(),
                            size_bytes,
                        });
                    }
                }
            }
        }
        discovered_shaders.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    }

    let make_avail = |path: Option<PathBuf>, ok_label: &str, missing_label: &str| ToolAvailability {
        available: path.is_some(),
        detail: if path.is_some() {
            ok_label.into()
        } else {
            missing_label.into()
        },
        path: path.map(|p| p.to_string_lossy().to_string()),
    };

    RuntimeDiagnostics {
        runtime_root: root.to_string_lossy().to_string(),
        mpv: make_avail(mpv_path, "Ready", "Missing"),
        mpc_hc: make_avail(mpc_path, "Ready", "Missing"),
        vspipe: make_avail(vspipe_path, "Ready", "Missing"),
        vapoursynth: make_avail(vs_core_path, "Ready", "Missing"),
        mvtools: make_avail(mvtools_path, "Ready", "Missing"),
        rife: make_avail(rife_path, "Ready", "Optional"),
        ffmpeg: make_avail(ffmpeg_path, "Ready", "Missing"),
        ffprobe: make_avail(ffprobe_path, "Ready", "Missing"),
        shaders_dir: shaders_dir
            .is_dir()
            .then(|| shaders_dir.to_string_lossy().to_string()),
        discovered_shaders,
        vs_filter_ax: vs_filter_ax.map(|p| p.to_string_lossy().to_string()),
        vsscript_dll: vsscript_dll.map(|p| p.to_string_lossy().to_string()),
        mpv64_dir: mpv64_dir
            .is_dir()
            .then(|| mpv64_dir.to_string_lossy().to_string()),
        plugins64_dir: plugins64_dir
            .is_dir()
            .then(|| plugins64_dir.to_string_lossy().to_string()),
        rife_dir: rife_dir
            .is_dir()
            .then(|| rife_dir.to_string_lossy().to_string()),
    }
}

pub fn parse_rational_fps(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((n_str, d_str)) = trimmed.split_once('/') {
        let num: f64 = n_str.trim().parse().ok()?;
        let den: f64 = d_str.trim().parse().ok()?;
        if num > 0.0 && den > 0.0 {
            let fps = num / den;
            if fps > 1.0 && fps < 1000.0 {
                return Some(fps);
            }
        }
        return None;
    }
    let fps: f64 = trimmed.parse().ok()?;
    if fps > 1.0 && fps < 1000.0 {
        Some(fps)
    } else {
        None
    }
}

pub fn probe_media(input: &str, custom_runtime_dir: Option<&str>) -> MediaProbe {
    let trimmed = input.trim();
    let url = is_url(trimmed);
    let file_name = if url {
        trimmed
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or(trimmed)
            .to_string()
    } else {
        Path::new(trimmed)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| trimmed.to_string())
    };

    let mut result = MediaProbe {
        path: trimmed.to_string(),
        file_name,
        is_url: url,
        source_fps: None,
        width: None,
        height: None,
        duration_secs: None,
        codec: None,
    };

    if url || !Path::new(trimmed).exists() {
        return result;
    }

    let diag = discover_runtime(custom_runtime_dir);
    let Some(ffprobe) = diag.ffprobe.path else {
        return result;
    };

    let mut cmd = Command::new(ffprobe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = cmd
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=avg_frame_rate,r_frame_rate,width,height,codec_name:format=duration",
            "-of",
            "json",
            trimmed,
        ])
        .output();

    let Ok(out) = output else {
        return result;
    };
    if !out.status.success() {
        return result;
    }

    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return result;
    };

    if let Some(stream) = json.get("streams").and_then(|s| s.get(0)) {
        let avg = stream.get("avg_frame_rate").and_then(|v| v.as_str());
        let r_rate = stream.get("r_frame_rate").and_then(|v| v.as_str());
        result.source_fps = avg
            .and_then(parse_rational_fps)
            .or_else(|| r_rate.and_then(parse_rational_fps));
        result.width = stream
            .get("width")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);
        result.height = stream
            .get("height")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);
        result.codec = stream
            .get("codec_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_ascii_uppercase());
    }

    if let Some(dur_str) = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| v.as_str())
    {
        result.duration_secs = dur_str.parse::<f64>().ok();
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rational_and_decimal_fps() {
        let ntsc = parse_rational_fps("30000/1001").unwrap();
        assert!((ntsc - 29.97002997).abs() < 0.001);

        let film = parse_rational_fps("24000/1001").unwrap();
        assert!((film - 23.97602397).abs() < 0.001);

        assert_eq!(parse_rational_fps("60/1"), Some(60.0));
        assert_eq!(parse_rational_fps("59.94"), Some(59.94));
        assert_eq!(parse_rational_fps("0/0"), None);
        assert_eq!(parse_rational_fps("invalid"), None);
    }

    #[test]
    fn url_detection_handles_schemes() {
        assert!(is_url("https://example.com/video.mp4"));
        assert!(is_url("rtsp://192.168.1.5/stream"));
        assert!(!is_url("D:\\Videos\\clip.mp4"));
        assert!(!is_url("/home/user/video.mkv"));
    }

    #[test]
    fn discovers_runtime_on_custom_temp_directory() {
        let tmp = std::env::temp_dir().join(format!("interpolateit-rt-{}", uuid::Uuid::new_v4()));
        let shaders = tmp.join("shaders");
        let plugins = tmp.join("runtime").join("plugins64");
        std::fs::create_dir_all(&shaders).unwrap();
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(shaders.join("test-upscale.glsl"), "// shader").unwrap();
        std::fs::write(plugins.join("libmvtools.dll"), "fake").unwrap();

        let diag = discover_runtime(Some(tmp.to_str().unwrap()));
        assert!(diag.shaders_dir.is_some());
        assert_eq!(diag.discovered_shaders.len(), 1);
        assert_eq!(diag.discovered_shaders[0].file_name, "test-upscale.glsl");
        #[cfg(windows)]
        assert!(diag.mvtools.available);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
