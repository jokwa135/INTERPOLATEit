use crate::isleit;
use crate::runtime::{probe_media, RuntimeDiagnostics};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ExportCodec {
    H264,
    Hevc,
    NvencH264,
    NvencHevc,
    ProRes,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ExportContainer {
    Mp4,
    Mkv,
    Mov,
}

impl ExportContainer {
    pub fn ext(self) -> &'static str {
        match self {
            ExportContainer::Mp4 => "mp4",
            ExportContainer::Mkv => "mkv",
            ExportContainer::Mov => "mov",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ExportStatus {
    Queued,
    Running,
    Done,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportJob {
    pub id: String,
    pub input_path: String,
    pub output_path: String,
    pub file_name: String,
    pub target_fps: u32,
    pub codec: ExportCodec,
    pub container: ExportContainer,
    pub status: ExportStatus,
    pub progress: f64,
    pub speed_fps: f64,
    pub eta_secs: Option<u64>,
    pub duration_secs: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueRequest {
    pub paths: Vec<String>,
    pub target_fps: u32,
    pub codec: ExportCodec,
    pub container: ExportContainer,
    pub output_dir: Option<String>,
}

pub struct ExportManager {
    jobs: Arc<Mutex<Vec<ExportJob>>>,
    running: Arc<AtomicBool>,
    cancel_requested: Arc<AtomicBool>,
    active_child: Arc<Mutex<Option<Child>>>,
}

impl Default for ExportManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExportManager {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(Mutex::new(Vec::new())),
            running: Arc::new(AtomicBool::new(false)),
            cancel_requested: Arc::new(AtomicBool::new(false)),
            active_child: Arc::new(Mutex::new(None)),
        }
    }

    pub fn list_jobs(&self) -> Vec<ExportJob> {
        self.jobs.lock().unwrap().clone()
    }

    pub fn enqueue(&self, req: EnqueueRequest, custom_runtime_dir: Option<&str>) -> Vec<ExportJob> {
        let mut added = Vec::new();
        let target_fps = req.target_fps.clamp(24, 240);
        let mut guard = self.jobs.lock().unwrap();
        for raw_path in req.paths {
            let trimmed = raw_path.trim();
            if trimmed.is_empty() {
                continue;
            }
            let input = Path::new(trimmed);
            let file_name = input
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| trimmed.to_string());
            let output_path = build_output_path(
                input,
                req.output_dir.as_deref(),
                target_fps,
                req.container,
            );
            let probe = probe_media(trimmed, custom_runtime_dir);
            let job = ExportJob {
                id: Uuid::new_v4().to_string(),
                input_path: trimmed.to_string(),
                output_path: output_path.to_string_lossy().to_string(),
                file_name,
                target_fps,
                codec: req.codec,
                container: req.container,
                status: ExportStatus::Queued,
                progress: 0.0,
                speed_fps: 0.0,
                eta_secs: None,
                duration_secs: probe.duration_secs,
                error: None,
            };
            added.push(job.clone());
            guard.push(job);
        }
        added
    }

    pub fn remove_job(&self, id: &str) -> Result<(), String> {
        let mut guard = self.jobs.lock().unwrap();
        if let Some(pos) = guard.iter().position(|j| j.id == id) {
            if guard[pos].status == ExportStatus::Running {
                return Err("Cancel the active export before removing it.".into());
            }
            guard.remove(pos);
        }
        Ok(())
    }

    pub fn clear_finished(&self) {
        let mut guard = self.jobs.lock().unwrap();
        guard.retain(|j| matches!(j.status, ExportStatus::Queued | ExportStatus::Running));
    }

    pub fn cancel_active(&self) {
        self.cancel_requested.store(true, Ordering::SeqCst);
        if let Some(mut child) = self.active_child.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn start_queue(&self, diag: RuntimeDiagnostics) -> Result<(), String> {
        let Some(ffmpeg_path) = diag.ffmpeg.path.clone() else {
            return Err("FFmpeg was not found. Install FFmpeg to export interpolated videos.".into());
        };
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.cancel_requested.store(false, Ordering::SeqCst);

        let jobs = Arc::clone(&self.jobs);
        let running = Arc::clone(&self.running);
        let cancel_flag = Arc::clone(&self.cancel_requested);
        let active_child = Arc::clone(&self.active_child);

        std::thread::spawn(move || {
            loop {
                if cancel_flag.load(Ordering::SeqCst) {
                    break;
                }
                let next_job = {
                    let mut guard = jobs.lock().unwrap();
                    let found = guard.iter_mut().find(|j| j.status == ExportStatus::Queued);
                    if let Some(j) = found {
                        j.status = ExportStatus::Running;
                        j.error = None;
                        Some(j.clone())
                    } else {
                        None
                    }
                };

                let Some(job) = next_job else {
                    break;
                };

                let res = run_single_export(
                    &ffmpeg_path,
                    &job,
                    &jobs,
                    &cancel_flag,
                    &active_child,
                );

                let mut guard = jobs.lock().unwrap();
                if let Some(entry) = guard.iter_mut().find(|j| j.id == job.id) {
                    match res {
                        Ok(()) => {
                            entry.status = ExportStatus::Done;
                            entry.progress = 1.0;
                            entry.eta_secs = Some(0);
                            isleit::toast(&format!("{} rendered ({} FPS)", entry.file_name, entry.target_fps));
                        }
                        Err(err) if cancel_flag.load(Ordering::SeqCst) => {
                            entry.status = ExportStatus::Canceled;
                            entry.error = Some(err);
                        }
                        Err(err) => {
                            entry.status = ExportStatus::Failed;
                            entry.error = Some(err);
                        }
                    }
                }
            }

            isleit::clear_export_activity();
            running.store(false, Ordering::SeqCst);
        });

        Ok(())
    }
}

pub fn build_output_path(
    input: &Path,
    output_dir: Option<&str>,
    target_fps: u32,
    container: ExportContainer,
) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "video".into());
    let dir = output_dir
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| input.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    dir.join(format!("{stem}_{target_fps}fps.{}", container.ext()))
}

pub fn build_ffmpeg_export_args(job: &ExportJob) -> Vec<String> {
    let filter = format!(
        "minterpolate=fps={}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1",
        job.target_fps
    );
    let mut args = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-i".into(),
        job.input_path.clone(),
        "-vf".into(),
        filter,
        "-pix_fmt".into(),
        "yuv420p".into(),
    ];

    match job.codec {
        ExportCodec::H264 => {
            args.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "18"].map(String::from));
        }
        ExportCodec::Hevc => {
            args.extend(["-c:v", "libx265", "-preset", "medium", "-crf", "20"].map(String::from));
        }
        ExportCodec::NvencH264 => {
            args.extend(["-c:v", "h264_nvenc", "-preset", "p5", "-cq", "19"].map(String::from));
        }
        ExportCodec::NvencHevc => {
            args.extend(["-c:v", "hevc_nvenc", "-preset", "p5", "-cq", "21"].map(String::from));
        }
        ExportCodec::ProRes => {
            args.extend(["-c:v", "prores_ks", "-profile:v", "3"].map(String::from));
        }
    }

    if job.container == ExportContainer::Mp4 {
        args.extend(["-movflags", "+faststart"].map(String::from));
    }

    args.extend(["-c:a", "copy"].map(String::from));
    args.push(job.output_path.clone());
    args
}

#[derive(Debug, Default, PartialEq)]
pub struct ProgressTick {
    pub out_time_secs: Option<f64>,
    pub fps: Option<f64>,
    pub ended: bool,
}

pub fn parse_ffmpeg_progress_line(line: &str, tick: &mut ProgressTick) {
    let trimmed = line.trim();
    if let Some((k, v)) = trimmed.split_once('=') {
        match k {
            "out_time_us" | "out_time_ms" => {
                if let Ok(us) = v.trim().parse::<i64>() {
                    if us >= 0 {
                        tick.out_time_secs = Some(us as f64 / 1_000_000.0);
                    }
                }
            }
            "fps" => {
                if let Ok(fps) = v.trim().parse::<f64>() {
                    if fps >= 0.0 {
                        tick.fps = Some(fps);
                    }
                }
            }
            "progress" if v.trim() == "end" => {
                tick.ended = true;
            }
            _ => {}
        }
    }
}

fn run_single_export(
    ffmpeg_path: &str,
    job: &ExportJob,
    jobs: &Arc<Mutex<Vec<ExportJob>>>,
    cancel_flag: &Arc<AtomicBool>,
    active_child: &Arc<Mutex<Option<Child>>>,
) -> Result<(), String> {
    if let Some(parent) = Path::new(&job.output_path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create output dir: {e}"))?;
    }

    let args = build_ffmpeg_export_args(job);
    let mut cmd = Command::new(ffmpeg_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn ffmpeg: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *active_child.lock().unwrap() = Some(child);

    let stderr_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut err) = stderr {
            let _ = std::io::Read::read_to_string(&mut err, &mut buf);
        }
        buf
    });

    let started = std::time::Instant::now();
    let mut tick = ProgressTick::default();
    if let Some(out) = stdout {
        let reader = BufReader::new(out);
        for line in reader.lines().map_while(Result::ok) {
            if cancel_flag.load(Ordering::SeqCst) {
                break;
            }
            parse_ffmpeg_progress_line(&line, &mut tick);
            if line.starts_with("progress=") {
                let progress = match (tick.out_time_secs, job.duration_secs) {
                    (Some(cur), Some(dur)) if dur > 0.1 => (cur / dur).clamp(0.0, 0.99),
                    _ => 0.0,
                };
                let elapsed = started.elapsed().as_secs_f64();
                let eta = if progress > 0.01 && elapsed > 0.5 {
                    Some(((elapsed / progress) - elapsed).max(0.0) as u64)
                } else {
                    None
                };
                let fps = tick.fps.unwrap_or(0.0);
                {
                    let mut guard = jobs.lock().unwrap();
                    if let Some(entry) = guard.iter_mut().find(|j| j.id == job.id) {
                        entry.progress = progress;
                        entry.speed_fps = fps;
                        entry.eta_secs = eta;
                    }
                }
                let pct = (progress * 100.0).round() as u32;
                isleit::push_export_activity(
                    &format!("INTERPOLATEit · {}", job.file_name),
                    progress,
                    &format!("{pct}%"),
                    &format!("{} FPS · {:.0} fps", job.target_fps, fps),
                );
            }
        }
    }

    let status = {
        let mut guard = active_child.lock().unwrap();
        if let Some(mut c) = guard.take() {
            c.wait().map_err(|e| format!("wait ffmpeg: {e}"))?
        } else {
            return Err("Canceled".into());
        }
    };

    let err_text = stderr_handle.join().unwrap_or_default();
    if cancel_flag.load(Ordering::SeqCst) {
        return Err("Canceled".into());
    }
    if !status.success() {
        let msg = err_text.trim();
        return Err(if msg.is_empty() {
            format!("FFmpeg exited with code {:?}", status.code())
        } else {
            msg.lines().last().unwrap_or(msg).to_string()
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_output_filename_with_target_fps_and_container() {
        let input = PathBuf::from("clips").join("trailer.mkv");
        let export_dir = PathBuf::from("exports");
        let out = build_output_path(
            &input,
            Some(export_dir.to_str().unwrap()),
            120,
            ExportContainer::Mp4,
        );
        assert_eq!(out, export_dir.join("trailer_120fps.mp4"));

        let input_mp4 = PathBuf::from("clips").join("trailer.mp4");
        let same_dir = build_output_path(
            &input_mp4,
            None,
            60,
            ExportContainer::Mov,
        );
        assert_eq!(same_dir, PathBuf::from("clips").join("trailer_60fps.mov"));
    }

    #[test]
    fn generates_ffmpeg_minterpolate_args_for_codecs() {
        let job = ExportJob {
            id: "1".into(),
            input_path: r"D:\in.mp4".into(),
            output_path: r"D:\out.mp4".into(),
            file_name: "in.mp4".into(),
            target_fps: 120,
            codec: ExportCodec::NvencHevc,
            container: ExportContainer::Mp4,
            status: ExportStatus::Queued,
            progress: 0.0,
            speed_fps: 0.0,
            eta_secs: None,
            duration_secs: Some(30.0),
            error: None,
        };
        let args = build_ffmpeg_export_args(&job);
        assert!(args.iter().any(|a| a.contains("minterpolate=fps=120")));
        assert!(args.iter().any(|a| a == "hevc_nvenc"));
        assert!(args.iter().any(|a| a == "+faststart"));
        assert_eq!(args.last().map(String::as_str), Some(r"D:\out.mp4"));
    }

    #[test]
    fn parses_ffmpeg_progress_output_lines() {
        let mut tick = ProgressTick::default();
        parse_ffmpeg_progress_line("fps=48.5", &mut tick);
        parse_ffmpeg_progress_line("out_time_us=15000000", &mut tick);
        parse_ffmpeg_progress_line("progress=continue", &mut tick);

        assert_eq!(tick.fps, Some(48.5));
        assert_eq!(tick.out_time_secs, Some(15.0));
        assert!(!tick.ended);

        parse_ffmpeg_progress_line("progress=end", &mut tick);
        assert!(tick.ended);
    }
}
