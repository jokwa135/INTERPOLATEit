pub mod config;
pub mod display;
pub mod exporter;
pub mod isleit;
pub mod player;
pub mod runtime;
pub mod vpy;

use config::{load_config, save_config, AppConfig};
use display::{detect_primary_display, DisplayInfo};
use exporter::{EnqueueRequest, ExportJob, ExportManager};
use player::{LaunchResult, PlaybackTelemetry, PlayerController};
use runtime::{discover_runtime, probe_media, MediaProbe, RuntimeDiagnostics};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use tauri::{Manager, State};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub display: Mutex<DisplayInfo>,
    pub player: PlayerController,
    pub exporter: ExportManager,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub version: String,
    pub config: AppConfig,
    pub display: DisplayInfo,
    pub runtime: RuntimeDiagnostics,
    pub isleit_connected: bool,
    pub jobs: Vec<ExportJob>,
}

#[tauri::command]
fn get_bootstrap(state: State<'_, AppState>) -> BootstrapPayload {
    let cfg = state.config.lock().unwrap().clone();
    let display = detect_primary_display();
    *state.display.lock().unwrap() = display.clone();
    let diag = discover_runtime(cfg.custom_runtime_dir.as_deref());
    BootstrapPayload {
        version: env!("CARGO_PKG_VERSION").into(),
        config: cfg,
        display,
        runtime: diag,
        isleit_connected: isleit::is_connected(),
        jobs: state.exporter.list_jobs(),
    }
}

#[tauri::command]
fn save_app_config(next: AppConfig, state: State<'_, AppState>) -> Result<AppConfig, String> {
    let mut clean = next;
    clean.sanitize();
    let prev_preset = state.config.lock().unwrap().preset;
    save_config(&clean)?;
    *state.config.lock().unwrap() = clean.clone();

    if prev_preset != clean.preset {
        let hz = state.display.lock().unwrap().refresh_hz;
        isleit::toast(&format!("Preset · {}", clean.preset_label(hz)));
    }
    Ok(clean)
}

#[tauri::command]
fn refresh_runtime(state: State<'_, AppState>) -> RuntimeDiagnostics {
    let custom = state.config.lock().unwrap().custom_runtime_dir.clone();
    discover_runtime(custom.as_deref())
}

#[tauri::command]
fn probe_media_info(input: String, state: State<'_, AppState>) -> MediaProbe {
    let custom = state.config.lock().unwrap().custom_runtime_dir.clone();
    probe_media(&input, custom.as_deref())
}

#[tauri::command]
fn pick_video_file() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose Video")
        .add_filter(
            "Video",
            &["mp4", "mkv", "mov", "webm", "avi", "m4v", "ts", "flv"],
        )
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_video_files() -> Vec<String> {
    rfd::FileDialog::new()
        .set_title("Add Videos")
        .add_filter(
            "Video",
            &["mp4", "mkv", "mov", "webm", "avi", "m4v", "ts", "flv"],
        )
        .pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

#[tauri::command]
fn pick_folder(title: Option<String>) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(title.unwrap_or_else(|| "Select Folder".into()))
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn launch_playback(media: String, state: State<'_, AppState>) -> Result<LaunchResult, String> {
    let (cfg, hz) = {
        let mut guard = state.config.lock().unwrap();
        guard.record_recent_media(&media);
        let _ = save_config(&guard);
        let hz = state.display.lock().unwrap().refresh_hz;
        (guard.clone(), hz)
    };
    let diag = discover_runtime(cfg.custom_runtime_dir.as_deref());
    state.player.launch(&media, &cfg, &diag, hz)
}

#[tauri::command]
fn stop_playback(state: State<'_, AppState>) -> Result<(), String> {
    state.player.stop()
}

#[tauri::command]
fn get_telemetry(state: State<'_, AppState>) -> PlaybackTelemetry {
    state.player.telemetry()
}

#[tauri::command]
fn player_toggle_pause(state: State<'_, AppState>) -> Result<bool, String> {
    state.player.toggle_pause()
}

#[tauri::command]
fn player_toggle_interpolation(state: State<'_, AppState>) -> Result<bool, String> {
    state.player.toggle_interpolation()
}

#[tauri::command]
fn player_seek(seconds: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.seek(seconds)
}

#[tauri::command]
fn player_set_volume(volume: f64, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_volume(volume)
}

#[tauri::command]
fn player_toggle_fullscreen(state: State<'_, AppState>) -> Result<(), String> {
    state.player.toggle_fullscreen()
}

#[tauri::command]
fn export_enqueue(req: EnqueueRequest, state: State<'_, AppState>) -> Vec<ExportJob> {
    let custom = state.config.lock().unwrap().custom_runtime_dir.clone();
    state.exporter.enqueue(req, custom.as_deref())
}

#[tauri::command]
fn export_start(state: State<'_, AppState>) -> Result<(), String> {
    let custom = state.config.lock().unwrap().custom_runtime_dir.clone();
    let diag = discover_runtime(custom.as_deref());
    state.exporter.start_queue(diag)
}

#[tauri::command]
fn export_cancel(state: State<'_, AppState>) {
    state.exporter.cancel_active();
}

#[tauri::command]
fn export_list(state: State<'_, AppState>) -> Vec<ExportJob> {
    state.exporter.list_jobs()
}

#[tauri::command]
fn export_remove(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.exporter.remove_job(&id)
}

#[tauri::command]
fn export_clear_finished(state: State<'_, AppState>) {
    state.exporter.clear_finished();
}

#[tauri::command]
fn send_to_isleit_shelf(paths: Vec<String>) -> Result<(), String> {
    isleit::shelf_add(paths)
}

#[tauri::command]
fn open_path(target: String) -> Result<(), String> {
    let p = Path::new(&target);
    let to_open = if p.is_file() {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    open::that(to_open).map_err(|e| format!("open path: {e}"))
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("Only http/https URLs are permitted.".into());
    }
    open::that(&url).map_err(|e| format!("open url: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = load_config();
    let display = detect_primary_display();
    let state = AppState {
        config: Mutex::new(cfg),
        display: Mutex::new(display),
        player: PlayerController::new(),
        exporter: ExportManager::new(),
    };

    let auto_exit_ms = std::env::var("INTERPOLATEIT_SMOKE_EXIT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok());

    let app = tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            isleit::register_startup();
            if let Some(ms) = auto_exit_ms {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                    isleit::clear_all_sync();
                    handle.exit(0);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            save_app_config,
            refresh_runtime,
            probe_media_info,
            pick_video_file,
            pick_video_files,
            pick_folder,
            launch_playback,
            stop_playback,
            get_telemetry,
            player_toggle_pause,
            player_toggle_interpolation,
            player_seek,
            player_set_volume,
            player_toggle_fullscreen,
            export_enqueue,
            export_start,
            export_cancel,
            export_list,
            export_remove,
            export_clear_finished,
            send_to_isleit_shelf,
            open_path,
            open_external_url,
        ])
        .build(tauri::generate_context!())
        .expect("error building INTERPOLATEit");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(st) = app_handle.try_state::<AppState>() {
                st.exporter.cancel_active();
                let _ = st.player.stop();
            }
            isleit::clear_all_sync();
        }
    });
}
