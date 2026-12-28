use crate::config::{AppConfig, EngineMode, PlayerPreference, ShaderCategory, UpscaleMode};
use crate::isleit;
use crate::runtime::{is_url, probe_media, RuntimeDiagnostics};
use crate::vpy::{write_script_file, VpyParams};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackTelemetry {
    pub active: bool,
    pub player_name: String,
    pub ipc_connected: bool,
    pub media_path: Option<String>,
    pub media_title: Option<String>,
    pub interpolation_enabled: bool,
    pub target_fps: Option<u32>,
    pub source_fps: Option<f64>,
    pub output_fps: Option<f64>,
    pub dropped_frames: u64,
    pub paused: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f64,
    pub fullscreen: bool,
    pub script_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub player: String,
    pub args: Vec<String>,
    pub source_fps: Option<f64>,
    pub target_fps: Option<u32>,
    pub script_path: Option<String>,
    pub ipc_endpoint: String,
}

pub struct PlayerController {
    inner: Mutex<PlayerState>,
}

struct PlayerState {
    child: Option<Child>,
    player_name: String,
    media_path: Option<String>,
    media_title: Option<String>,
    source_fps: Option<f64>,
    target_fps: Option<u32>,
    interpolation_enabled: bool,
    script_path: Option<String>,
    vf_arg: Option<String>,
    ipc_endpoint: String,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerController {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(PlayerState {
                child: None,
                player_name: String::new(),
                media_path: None,
                media_title: None,
                source_fps: None,
                target_fps: None,
                interpolation_enabled: false,
                script_path: None,
                vf_arg: None,
                ipc_endpoint: default_ipc_endpoint(),
            }),
        }
    }

    pub fn launch(
        &self,
        media: &str,
        cfg: &AppConfig,
        diag: &RuntimeDiagnostics,
        display_hz: u32,
    ) -> Result<LaunchResult, String> {
        let trimmed = media.trim();
        if trimmed.is_empty() {
            return Err("Select a video file or enter a stream URL first.".into());
        }
        let media_is_url = is_url(trimmed);
        if !media_is_url && !Path::new(trimmed).exists() {
            return Err("Selected media file or folder was not found.".into());
        }

        // Stop any existing managed playback cleanly first
        let _ = self.stop();

        let (player_path, is_mpc) = resolve_player(cfg.player, diag, media_is_url)?;
        let probe = probe_media(trimmed, cfg.custom_runtime_dir.as_deref());
        let target_fps = cfg.resolved_target_fps(display_hz);

        // Validate engine plugin if interpolation requested
        let mut interpolation_active = target_fps.is_some();
        if interpolation_active {
            match cfg.engine {
                EngineMode::Motion => {
                    if !diag.mvtools.available && !diag.vapoursynth.available {
                        interpolation_active = false;
                    }
                }
                EngineMode::RifeFast | EngineMode::RifeBalanced | EngineMode::RifeQuality => {
                    if !diag.rife.available {
                        return Err(
                            "RIFE runtime not found. Switch engine to Motion or install RIFE runtime."
                                .into(),
                        );
                    }
                }
            }
        }

        let scripts_dir = crate::config::config_dir().join("generated");
        let mut vpy_params = VpyParams::from_config(cfg, diag, display_hz, probe.source_fps, None);
        if !interpolation_active {
            vpy_params.target_fps = None;
        }

        let script_path = if interpolation_active {
            let path = write_script_file(&scripts_dir, "motion-live.vpy", &vpy_params)?;
            Some(path)
        } else {
            None
        };

        let ipc_endpoint = default_ipc_endpoint();
        let (args, vf_arg) = if is_mpc {
            #[cfg(windows)]
            {
                let log_path = crate::config::config_dir().join("mpc-vs.log");
                configure_mpc_vapoursynth_filter(
                    interpolation_active,
                    script_path.as_deref(),
                    &log_path,
                    diag,
                )?;
            }
            (vec!["/new".into(), "/play".into(), trimmed.into()], None)
        } else {
            build_mpv_args(
                trimmed,
                media_is_url,
                cfg,
                diag,
                script_path.as_deref(),
                &ipc_endpoint,
            )
        };

        let mut cmd = Command::new(&player_path);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        // Inject VapourSynth / plugins runtime PATH & VSSCRIPT_PATH
        if let Some(vsscript) = &diag.vsscript_dll {
            cmd.env("VSSCRIPT_PATH", vsscript);
        }
        let mut extra_paths: Vec<String> = Vec::new();
        if let Some(d) = &diag.mpv64_dir {
            extra_paths.push(d.clone());
        }
        if let Some(d) = &diag.plugins64_dir {
            extra_paths.push(d.clone());
        }
        if let Some(d) = &diag.rife_dir {
            extra_paths.push(d.clone());
            let cuda = Path::new(d).join("vsmlrt-cuda");
            if cuda.is_dir() {
                extra_paths.push(cuda.to_string_lossy().to_string());
            }
        }
        if !extra_paths.is_empty() {
            let current_path = std::env::var("PATH").unwrap_or_default();
            #[cfg(windows)]
            let sep = ";";
            #[cfg(not(windows))]
            let sep = ":";
            cmd.env("PATH", format!("{}{sep}{current_path}", extra_paths.join(sep)));
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch player ({player_path}): {e}"))?;

        let player_name = Path::new(&player_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "player".into());

        let target_label = cfg.preset_label(display_hz);
        let sub_label = format!("{} · {}", probe.file_name, player_name);
        isleit::push_playback_card(&target_label, &sub_label, "LIVE", None);
        isleit::toast(&format!("Playing · {target_label}"));

        {
            let mut st = self.inner.lock().unwrap();
            st.child = Some(child);
            st.player_name = player_name;
            st.media_path = Some(trimmed.into());
            st.media_title = Some(probe.file_name);
            st.source_fps = probe.source_fps;
            st.target_fps = target_fps;
            st.interpolation_enabled = interpolation_active;
            st.script_path = script_path.as_ref().map(|p| p.to_string_lossy().to_string());
            st.vf_arg = vf_arg;
            st.ipc_endpoint = ipc_endpoint.clone();
        }

        Ok(LaunchResult {
            player: player_path,
            args,
            source_fps: probe.source_fps,
            target_fps,
            script_path: script_path.map(|p| p.to_string_lossy().to_string()),
            ipc_endpoint,
        })
    }

    pub fn stop(&self) -> Result<(), String> {
        let endpoint = {
            let st = self.inner.lock().unwrap();
            st.ipc_endpoint.clone()
        };
        let _ = send_mpv_ipc(&endpoint, &json!({ "command": ["quit"] }));

        let mut st = self.inner.lock().unwrap();
        if let Some(mut child) = st.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        st.media_path = None;
        st.media_title = None;
        st.interpolation_enabled = false;
        isleit::clear_playback_widget_sync();
        Ok(())
    }

    pub fn toggle_pause(&self) -> Result<bool, String> {
        let endpoint = self.inner.lock().unwrap().ipc_endpoint.clone();
        send_mpv_ipc(&endpoint, &json!({ "command": ["cycle", "pause"] }))?;
        let paused = query_mpv_property(&endpoint, "pause")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Ok(paused)
    }

    pub fn toggle_interpolation(&self) -> Result<bool, String> {
        let (endpoint, vf_arg, currently_enabled) = {
            let st = self.inner.lock().unwrap();
            (
                st.ipc_endpoint.clone(),
                st.vf_arg.clone(),
                st.interpolation_enabled,
            )
        };
        let next = !currently_enabled;
        if let Some(vf) = vf_arg {
            let cmd = if next {
                json!({ "command": ["vf", "add", vf] })
            } else {
                json!({ "command": ["vf", "remove", vf] })
            };
            send_mpv_ipc(&endpoint, &cmd)?;
        } else {
            send_mpv_ipc(&endpoint, &json!({ "command": ["cycle", "interpolation"] }))?;
        }
        let mut st = self.inner.lock().unwrap();
        st.interpolation_enabled = next;
        let badge = if next { "LIVE" } else { "BYPASS" };
        let val = if next {
            st.target_fps
                .map(|f| format!("{f} FPS"))
                .unwrap_or_else(|| "ON".into())
        } else {
            "Off".into()
        };
        let sub = st.media_title.clone().unwrap_or_default();
        isleit::push_playback_card(&val, &sub, badge, None);
        Ok(next)
    }

    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        let endpoint = self.inner.lock().unwrap().ipc_endpoint.clone();
        send_mpv_ipc(
            &endpoint,
            &json!({ "command": ["seek", seconds, "relative"] }),
        )?;
        Ok(())
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        let clamped = volume.clamp(0.0, 150.0);
        let endpoint = self.inner.lock().unwrap().ipc_endpoint.clone();
        send_mpv_ipc(
            &endpoint,
            &json!({ "command": ["set_property", "volume", clamped] }),
        )?;
        Ok(())
    }

    pub fn toggle_fullscreen(&self) -> Result<(), String> {
        let endpoint = self.inner.lock().unwrap().ipc_endpoint.clone();
        send_mpv_ipc(&endpoint, &json!({ "command": ["cycle", "fullscreen"] }))?;
        Ok(())
    }

    pub fn telemetry(&self) -> PlaybackTelemetry {
        let mut st = self.inner.lock().unwrap();
        let active = match st.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(None) => true,
                _ => {
                    st.child = None;
                    false
                }
            },
            None => false,
        };

        if !active {
            return PlaybackTelemetry::default();
        }

        let endpoint = st.ipc_endpoint.clone();
        let mut tel = PlaybackTelemetry {
            active: true,
            player_name: st.player_name.clone(),
            ipc_connected: false,
            media_path: st.media_path.clone(),
            media_title: st.media_title.clone(),
            interpolation_enabled: st.interpolation_enabled,
            target_fps: st.target_fps,
            source_fps: st.source_fps,
            output_fps: None,
            dropped_frames: 0,
            paused: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 100.0,
            fullscreen: false,
            script_path: st.script_path.clone(),
        };
        drop(st);

        if let Some(vf_fps) = query_mpv_property(&endpoint, "estimated-vf-fps").and_then(|v| v.as_f64()) {
            tel.ipc_connected = true;
            tel.output_fps = Some(vf_fps);
        }
        if let Some(c_fps) = query_mpv_property(&endpoint, "container-fps").and_then(|v| v.as_f64()) {
            tel.ipc_connected = true;
            if c_fps > 1.0 {
                tel.source_fps = Some(c_fps);
            }
        }
        if let Some(drops) =
            query_mpv_property(&endpoint, "frame-drop-count").and_then(|v| v.as_u64())
        {
            tel.dropped_frames = drops;
        }
        if let Some(p) = query_mpv_property(&endpoint, "pause").and_then(|v| v.as_bool()) {
            tel.paused = p;
        }
        if let Some(pos) = query_mpv_property(&endpoint, "time-pos").and_then(|v| v.as_f64()) {
            tel.position_secs = pos;
        }
        if let Some(dur) = query_mpv_property(&endpoint, "duration").and_then(|v| v.as_f64()) {
            tel.duration_secs = dur;
        }
        if let Some(vol) = query_mpv_property(&endpoint, "volume").and_then(|v| v.as_f64()) {
            tel.volume = vol;
        }
        if let Some(fs_val) = query_mpv_property(&endpoint, "fullscreen").and_then(|v| v.as_bool()) {
            tel.fullscreen = fs_val;
        }

        tel
    }
}

pub fn default_ipc_endpoint() -> String {
    #[cfg(windows)]
    {
        r"\\.\pipe\interpolateit-mpv".into()
    }
    #[cfg(not(windows))]
    {
        "/tmp/interpolateit-mpv.sock".into()
    }
}

fn resolve_player(
    pref: PlayerPreference,
    diag: &RuntimeDiagnostics,
    is_stream_url: bool,
) -> Result<(String, bool), String> {
    if is_stream_url {
        if let Some(mpv) = &diag.mpv.path {
            return Ok((mpv.clone(), false));
        }
        return Err("MPV is required for URL playback. Install mpv or place mpv in runtime/mpv64.".into());
    }

    match pref {
        PlayerPreference::Mpv => diag
            .mpv
            .path
            .clone()
            .map(|p| (p, false))
            .ok_or_else(|| "MPV was not found on this system.".into()),
        PlayerPreference::MpcHc => diag
            .mpc_hc
            .path
            .clone()
            .map(|p| (p, true))
            .ok_or_else(|| "MPC-HC / MPC-BE was not found on this system.".into()),
        PlayerPreference::Auto => {
            if let Some(mpv) = &diag.mpv.path {
                Ok((mpv.clone(), false))
            } else if let Some(mpc) = &diag.mpc_hc.path {
                Ok((mpc.clone(), true))
            } else {
                Err("No supported player found. Install mpv or MPC-HC64.".into())
            }
        }
    }
}

pub fn format_vapoursynth_vf(script_path: &Path) -> String {
    let posix = script_path.to_string_lossy().replace('\\', "/");
    format!(
        "vapoursynth=%{}%{}:buffered-frames=4:concurrent-frames=4",
        posix.len(),
        posix
    )
}

pub fn build_mpv_args(
    media: &str,
    media_is_url: bool,
    cfg: &AppConfig,
    diag: &RuntimeDiagnostics,
    script_path: Option<&Path>,
    ipc_endpoint: &str,
) -> (Vec<String>, Option<String>) {
    let mut args = vec![
        format!("--input-ipc-server={ipc_endpoint}"),
        format!("--hwdec={}", cfg.hw_decode.mpv_value()),
        "--keep-open=yes".into(),
    ];

    if media_is_url {
        args.push("--ytdl=yes".into());
    } else {
        args.push("--ytdl=no".into());
        args.push("--load-unsafe-playlists=no".into());
    }

    let mut vf_arg = None;
    if let Some(script) = script_path {
        let vf = format_vapoursynth_vf(script);
        args.push(format!("--vf={vf}"));
        vf_arg = Some(vf);
        args.push(format!("--video-sync={}", cfg.audio_sync.mpv_value()));
        args.push("--interpolation=no".into());
        args.push("--framedrop=decoder+vo".into());
        args.push("--audio-buffer=0.2".into());
        #[cfg(windows)]
        args.push("--ao=wasapi".into());
        args.push("--audio-normalize-downmix=no".into());
    }

    let mut needs_gpu_hq = cfg.gpu_accel && cfg.upscale != UpscaleMode::Off;
    let mut active_sharpen: Option<f32> = None;
    let mut active_deband = cfg.deband;
    let mut active_denoise: Option<f32> = None;
    let mut shader_files: Vec<String> = Vec::new();

    let shaders_dir = diag.shaders_dir.as_deref().map(PathBuf::from);

    // Apply upscale presets preserved from legacy app
    match cfg.upscale {
        UpscaleMode::Vs15x | UpscaleMode::Vs2x | UpscaleMode::Vs4x => {
            active_sharpen = Some(0.2);
        }
        UpscaleMode::Sharp => {
            active_sharpen = Some(0.5);
        }
        UpscaleMode::RavuLite => {
            if let Some(dir) = &shaders_dir {
                let p = dir.join("ravu-lite-ar-r3.hook");
                if p.is_file() {
                    shader_files.push(p.to_string_lossy().to_string());
                }
            }
        }
        UpscaleMode::RavuZoom => {
            if let Some(dir) = &shaders_dir {
                let p = dir.join("ravu-zoom-ar-r3.hook");
                if p.is_file() {
                    shader_files.push(p.to_string_lossy().to_string());
                }
            }
        }
        UpscaleMode::GpuSharp | UpscaleMode::Off => {}
    }

    // Apply enabled Shader pipeline entries in order
    let mut sorted = cfg.shaders.clone();
    sorted.sort_by_key(|s| s.order);
    for entry in sorted.into_iter().filter(|s| s.enabled) {
        needs_gpu_hq = true;
        match entry.category {
            ShaderCategory::Sharpen => {
                let amount = (f32::from(entry.strength) / 100.0).clamp(0.1, 1.0);
                active_sharpen = Some(amount);
            }
            ShaderCategory::Deband => {
                active_deband = true;
            }
            ShaderCategory::Denoise => {
                let luma = (f32::from(entry.strength) / 25.0).clamp(0.5, 4.0);
                active_denoise = Some(luma);
            }
            ShaderCategory::Upscale | ShaderCategory::Custom => {
                if let Some(fname) = entry.file_name {
                    let candidate = if Path::new(&fname).is_absolute() {
                        PathBuf::from(&fname)
                    } else if let Some(dir) = &shaders_dir {
                        dir.join(&fname)
                    } else {
                        PathBuf::from(&fname)
                    };
                    if candidate.is_file() {
                        let s = candidate.to_string_lossy().to_string();
                        if !shader_files.contains(&s) {
                            shader_files.push(s);
                        }
                    }
                }
            }
        }
    }

    if needs_gpu_hq {
        args.push("--profile=gpu-hq".into());
        args.push("--scale=ewa_lanczossharp".into());
        args.push("--cscale=ewa_lanczossharp".into());
        args.push("--dscale=mitchell".into());
    }
    if let Some(sharp) = active_sharpen {
        args.push(format!("--sharpen={sharp:.2}"));
    }
    if active_deband {
        args.push("--deband=yes".into());
    }
    if let Some(luma) = active_denoise {
        args.push(format!("--vf-append=lavfi=[hqdn3d={luma:.1}:{luma:.1}:3:3]"));
    }
    for shader in shader_files {
        args.push(format!("--glsl-shaders-append={shader}"));
    }

    args.push(media.into());
    (args, vf_arg)
}

pub fn format_ipc_command(payload: &Value) -> Result<String, String> {
    let mut line = serde_json::to_string(payload).map_err(|e| format!("encode ipc: {e}"))?;
    line.push('\n');
    Ok(line)
}

#[cfg(windows)]
fn send_mpv_ipc(pipe_path: &str, payload: &Value) -> Result<Value, String> {
    let line = format_ipc_command(payload)?;
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_path)
        .map_err(|e| format!("open mpv pipe: {e}"))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("write mpv pipe: {e}"))?;
    file.flush().map_err(|e| format!("flush mpv pipe: {e}"))?;

    let mut reader = BufReader::new(file);
    let mut resp = String::new();
    let _ = reader.read_line(&mut resp);
    serde_json::from_str::<Value>(resp.trim()).map_err(|e| format!("parse mpv reply: {e}"))
}

#[cfg(not(windows))]
fn send_mpv_ipc(socket_path: &str, payload: &Value) -> Result<Value, String> {
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let line = format_ipc_command(payload)?;
    let mut stream =
        UnixStream::connect(socket_path).map_err(|e| format!("connect mpv socket: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("write mpv socket: {e}"))?;
    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    let _ = reader.read_line(&mut resp);
    serde_json::from_str::<Value>(resp.trim()).map_err(|e| format!("parse mpv reply: {e}"))
}

fn query_mpv_property(endpoint: &str, prop: &str) -> Option<Value> {
    let reply = send_mpv_ipc(
        endpoint,
        &json!({ "command": ["get_property", prop] }),
    )
    .ok()?;
    parse_ipc_property_data(&reply)
}

pub fn parse_ipc_property_data(reply: &Value) -> Option<Value> {
    if reply.get("error").and_then(|v| v.as_str()) == Some("success") {
        reply.get("data").cloned()
    } else {
        None
    }
}

#[cfg(windows)]
fn configure_mpc_vapoursynth_filter(
    enabled: bool,
    script_path: Option<&Path>,
    log_path: &Path,
    diag: &RuntimeDiagnostics,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let Some(vs_filter) = &diag.vs_filter_ax else {
        if enabled {
            return Err("VapourSynth DirectShow filter (vapoursynth_filter_64.ax) not found.".into());
        }
        return Ok(());
    };
    let vsscript = diag.vsscript_dll.as_deref().unwrap_or("");
    let path_val = format!(
        "{};{}",
        diag.mpv64_dir.as_deref().unwrap_or(""),
        diag.plugins64_dir.as_deref().unwrap_or("")
    );

    let run_reg = |args: &[&str]| {
        let _ = Command::new("reg")
            .args(args)
            .creation_flags(0x0800_0000)
            .output();
    };

    let app_path_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\mpc-hc64.exe";
    run_reg(&["add", app_path_key, "/v", "Path", "/t", "REG_SZ", "/d", &path_val, "/f"]);
    if !vsscript.is_empty() {
        run_reg(&["add", r"HKCU\Environment", "/v", "VSSCRIPT_PATH", "/t", "REG_SZ", "/d", vsscript, "/f"]);
    }

    let vs_reg = r"HKCU\Software\AviSynthFilter\VapourSynth Filter";
    let script_str = if enabled {
        script_path
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let log_str = if enabled {
        log_path.to_string_lossy().to_string()
    } else {
        String::new()
    };
    run_reg(&["add", vs_reg, "/v", "InitialSrcBuffer", "/t", "REG_DWORD", "/d", "4", "/f"]);
    run_reg(&["add", vs_reg, "/v", "ScriptFile", "/t", "REG_SZ", "/d", &script_str, "/f"]);
    run_reg(&["add", vs_reg, "/v", "LogFile", "/t", "REG_SZ", "/d", &log_str, "/f"]);

    let mpc_key = r"HKCU\Software\MPC-HC\MPC-HC\Filters\x64\0000";
    run_reg(&["add", mpc_key, "/v", "SourceType", "/t", "REG_DWORD", "/d", "1", "/f"]);
    run_reg(&["add", mpc_key, "/v", "Enabled", "/t", "REG_DWORD", "/d", if enabled { "1" } else { "0" }, "/f"]);
    run_reg(&["add", mpc_key, "/v", "Name", "/t", "REG_SZ", "/d", "VapourSynth Filter", "/f"]);
    run_reg(&["add", mpc_key, "/v", "CLSID", "/t", "REG_SZ", "/d", "{3AB7506B-FC4A-4144-8EE3-A97FAB4F9CB3}", "/f"]);
    run_reg(&["add", mpc_key, "/v", "Path", "/t", "REG_SZ", "/d", vs_filter, "/f"]);
    run_reg(&["add", mpc_key, "/v", "LoadType", "/t", "REG_DWORD", "/d", "0", "/f"]);
    run_reg(&["add", mpc_key, "/v", "Merit", "/t", "REG_DWORD", "/d", "8388608", "/f"]);

    let video_type = "{73646976-0000-0010-8000-00AA00389B71}";
    let subtypes = [
        "{3231564E-0000-0010-8000-00AA00389B71}",
        "{32315659-0000-0010-8000-00AA00389B71}",
        "{30323449-0000-0010-8000-00AA00389B71}",
        "{56555949-0000-0010-8000-00AA00389B71}",
        "{30313050-0000-0010-8000-00AA00389B71}",
        "{36313050-0000-0010-8000-00AA00389B71}",
    ];
    for (idx, sub) in subtypes.iter().enumerate() {
        let i0 = format!("{:04}", idx * 2);
        let i1 = format!("{:04}", idx * 2 + 1);
        let org0 = format!("org{i0}");
        let org1 = format!("org{i1}");
        let mod0 = format!("mod{i0}");
        let mod1 = format!("mod{i1}");
        run_reg(&["add", mpc_key, "/v", &org0, "/t", "REG_SZ", "/d", video_type, "/f"]);
        run_reg(&["add", mpc_key, "/v", &org1, "/t", "REG_SZ", "/d", sub, "/f"]);
        run_reg(&["add", mpc_key, "/v", &mod0, "/t", "REG_SZ", "/d", video_type, "/f"]);
        run_reg(&["add", mpc_key, "/v", &mod1, "/t", "REG_SZ", "/d", sub, "/f"]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::discover_runtime;

    #[test]
    fn builds_mpv_args_with_vapoursynth_audio_sync_and_shaders() {
        let mut cfg = AppConfig {
            deband: true,
            ..AppConfig::default()
        };
        cfg.shaders[2].enabled = true; // Sharpen
        cfg.shaders[2].strength = 60;
        let diag = discover_runtime(None);
        let script = PathBuf::from(r"D:\Temp\motion-live.vpy");

        let (args, vf) = build_mpv_args(
            r"D:\Clips\sample.mp4",
            false,
            &cfg,
            &diag,
            Some(&script),
            r"\\.\pipe\interpolateit-mpv",
        );

        assert!(vf.is_some());
        assert!(args.iter().any(|a| a == r"--input-ipc-server=\\.\pipe\interpolateit-mpv"));
        assert!(args.iter().any(|a| a.starts_with("--vf=vapoursynth=%23%D:/Temp/motion-live.vpy")));
        assert!(args.iter().any(|a| a == "--video-sync=audio"));
        assert!(args.iter().any(|a| a == "--framedrop=decoder+vo"));
        assert!(args.iter().any(|a| a == "--deband=yes"));
        assert!(args.iter().any(|a| a == "--sharpen=0.60"));
        assert_eq!(args.last().map(String::as_str), Some(r"D:\Clips\sample.mp4"));
    }

    #[test]
    fn enables_ytdl_only_for_stream_urls() {
        let cfg = AppConfig::default();
        let diag = discover_runtime(None);
        let (url_args, _) = build_mpv_args(
            "https://example.com/stream.m3u8",
            true,
            &cfg,
            &diag,
            None,
            "/tmp/test.sock",
        );
        assert!(url_args.iter().any(|a| a == "--ytdl=yes"));

        let (file_args, _) = build_mpv_args(
            "D:\\clip.mp4",
            false,
            &cfg,
            &diag,
            None,
            "/tmp/test.sock",
        );
        assert!(file_args.iter().any(|a| a == "--ytdl=no"));
    }

    #[test]
    fn formats_and_parses_mpv_ipc_json_messages() {
        let framed = format_ipc_command(&json!({ "command": ["get_property", "estimated-vf-fps"] }))
            .expect("frame");
        assert!(framed.ends_with('\n'));
        assert!(framed.contains("estimated-vf-fps"));

        let ok_reply = json!({ "data": 119.88, "request_id": 0, "error": "success" });
        assert_eq!(parse_ipc_property_data(&ok_reply), Some(json!(119.88)));

        let err_reply = json!({ "error": "property unavailable" });
        assert_eq!(parse_ipc_property_data(&err_reply), None);
    }
}
