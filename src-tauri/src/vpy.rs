use crate::config::{AppConfig, EngineMode};
use crate::runtime::RuntimeDiagnostics;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct VpyParams {
    pub target_fps: Option<u32>,
    pub source_fps_hint: Option<f64>,
    pub engine: EngineMode,
    pub output_scale: f32,
    pub smoothness: u8,
    pub artifact_masking: u8,
    pub scene_change: u8,
    pub threads: u8,
    pub plugins64_dir: String,
    pub rife_dir: String,
    pub offline_source: Option<String>,
}

impl VpyParams {
    pub fn from_config(
        cfg: &AppConfig,
        diag: &RuntimeDiagnostics,
        display_hz: u32,
        source_fps_hint: Option<f64>,
        offline_source: Option<String>,
    ) -> Self {
        let plugins64_dir = diag
            .plugins64_dir
            .clone()
            .unwrap_or_else(|| format!("{}\\runtime\\plugins64", diag.runtime_root));
        let rife_dir = diag
            .rife_dir
            .clone()
            .unwrap_or_else(|| format!("{}\\runtime\\rife", diag.runtime_root));

        Self {
            target_fps: cfg.resolved_target_fps(display_hz),
            source_fps_hint,
            engine: cfg.engine,
            output_scale: cfg.upscale.output_scale(),
            smoothness: cfg.smoothness,
            artifact_masking: cfg.artifact_masking,
            scene_change: cfg.scene_change,
            threads: cfg.threads.clamp(1, 32),
            plugins64_dir,
            rife_dir,
            offline_source,
        }
    }
}

fn py_quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

pub fn generate_vpy_script(params: &VpyParams) -> String {
    let Some(target_fps) = params.target_fps else {
        return generate_passthrough_script(params.offline_source.as_deref());
    };

    match params.engine {
        EngineMode::Motion => generate_motion_script(params, target_fps),
        EngineMode::RifeFast | EngineMode::RifeBalanced | EngineMode::RifeQuality => {
            generate_rife_script(params, target_fps)
        }
    }
}

fn generate_passthrough_script(offline_source: Option<&str>) -> String {
    if let Some(src) = offline_source {
        format!(
            "import vapoursynth as vs\ncore = vs.core\nclip = core.ffms2.Source(source={})\nclip.set_output()\n",
            py_quote(src)
        )
    } else {
        "import vapoursynth as vs\nclip = video_in if \"video_in\" in globals() else VpsFilterSource\nclip.set_output()\n".into()
    }
}

fn generate_motion_script(params: &VpyParams, target_fps: u32) -> String {
    let pel = if params.smoothness >= 75 { 2 } else { 1 };
    let blksize = if params.smoothness >= 80 { 8 } else { 16 };
    let overlap = if blksize == 8 { 2 } else { 4 };
    let searchparam = if params.smoothness >= 60 { 2 } else { 1 };

    let block_mode = if params.artifact_masking >= 70 {
        3
    } else if params.artifact_masking >= 35 {
        2
    } else {
        0
    };
    let badsad = 1600_i32 - (i32::from(params.artifact_masking) * 9); // 1600..700
    let thscd1 = 250_i32 + (i32::from(params.scene_change) * 3); // 250..550
    let thscd2 = 90_i32 + (i32::from(params.scene_change) * 8 / 10); // 90..170

    let fallback_fps = params
        .source_fps_hint
        .filter(|&f| f > 1.0 && f < 1000.0)
        .unwrap_or(30.0);

    let clip_loader = if let Some(src) = &params.offline_source {
        format!(
            "if hasattr(core, \"ffms2\"):\n    clip = core.ffms2.Source(source={q})\nelif hasattr(core, \"lsmas\"):\n    clip = core.lsmas.LWLibavSource(source={q})\nelse:\n    raise RuntimeError(\"No VapourSynth source plugin (ffms2/lsmas) available\")",
            q = py_quote(src)
        )
    } else {
        "clip = video_in if \"video_in\" in globals() else VpsFilterSource".into()
    };

    #[cfg(windows)]
    let mvtools_plugin = "libmvtools.dll";
    #[cfg(target_os = "macos")]
    let mvtools_plugin = "libmvtools.dylib";
    #[cfg(all(unix, not(target_os = "macos")))]
    let mvtools_plugin = "libmvtools.so";

    format!(
        r#"import os
import sys
import vapoursynth as vs
from math import gcd

core = vs.core
core.num_threads = {threads}

PLUGINS64_DIR = {plugins_dir}

if hasattr(os, "add_dll_directory") and os.path.isdir(PLUGINS64_DIR):
    os.add_dll_directory(PLUGINS64_DIR)

if not hasattr(core, "mv"):
    plugin_path = os.path.join(PLUGINS64_DIR, {mvtools})
    if os.path.isfile(plugin_path):
        core.std.LoadPlugin(plugin_path)

{clip_loader}

def valid_fps(value):
    try:
        fps = float(value)
    except Exception:
        return 0.0
    if 1.0 < fps < 1000.0:
        return fps
    return 0.0

container_fps_value = valid_fps(globals().get("container_fps", 0))
clip_fps = 0.0
if clip.fps_num > 0 and clip.fps_den > 0:
    clip_fps = valid_fps(clip.fps_num / clip.fps_den)
best_fps = container_fps_value or clip_fps or {fallback_fps:.4}
src_fps = best_fps
src = max(1, round(src_fps))

REQUESTED = {target_fps}
if REQUESTED > src:
    out_fps = float(REQUESTED)
else:
    out_fps = float(src * 2)

in_num = max(1, round(src_fps * 1000))
in_den = 1000
in_g = gcd(in_num, in_den) or 1
in_num //= in_g
in_den //= in_g

out_num = max(1, round(out_fps * 1000))
out_den = 1000
g = gcd(out_num, out_den) or 1
out_num //= g
out_den //= g

print("[INTERPOLATEit] motion src=%.4f target=%.2f out=%d/%d" % (src_fps, out_fps, out_num, out_den), file=sys.stderr)

input_um = clip.resize.Point(format=vs.YUV420P8)
input_m = core.std.AssumeFPS(input_um, fpsnum=in_num, fpsden=in_den)

sup = core.mv.Super(input_m, pel={pel}, sharp=1, rfilter=2)
bv = core.mv.Analyse(sup, isb=True, blksize={blksize}, overlap={overlap}, search=3, searchparam={searchparam}, badsad={badsad})
fv = core.mv.Analyse(sup, isb=False, blksize={blksize}, overlap={overlap}, search=3, searchparam={searchparam}, badsad={badsad})
smooth = core.mv.BlockFPS(input_m, sup, bv, fv, num=out_num, den=out_den, mode={block_mode}, thscd1={thscd1}, thscd2={thscd2})
smooth = core.std.AssumeFPS(smooth, fpsnum=out_num, fpsden=out_den)
OUTPUT_SCALE = {output_scale}
if OUTPUT_SCALE > 1:
    out_w = max(2, int(round(smooth.width * OUTPUT_SCALE / 2) * 2))
    out_h = max(2, int(round(smooth.height * OUTPUT_SCALE / 2) * 2))
    smooth = smooth.resize.Lanczos(width=out_w, height=out_h)
smooth.set_output()
"#,
        threads = params.threads,
        plugins_dir = py_quote(&params.plugins64_dir),
        mvtools = py_quote(mvtools_plugin),
        clip_loader = clip_loader,
        fallback_fps = fallback_fps,
        target_fps = target_fps,
        pel = pel,
        blksize = blksize,
        overlap = overlap,
        searchparam = searchparam,
        badsad = badsad,
        block_mode = block_mode,
        thscd1 = thscd1,
        thscd2 = thscd2,
        output_scale = params.output_scale,
    )
}

fn generate_rife_script(params: &VpyParams, target_fps: u32) -> String {
    let process_height = match params.engine {
        EngineMode::RifeQuality => 0,
        EngineMode::RifeBalanced => 720,
        EngineMode::RifeFast | EngineMode::Motion => 540,
    };
    let fallback_fps = params
        .source_fps_hint
        .filter(|&f| f > 1.0 && f < 1000.0)
        .unwrap_or(30.0);

    let clip_loader = if let Some(src) = &params.offline_source {
        format!("clip = core.ffms2.Source(source={})", py_quote(src))
    } else {
        "clip = video_in if \"video_in\" in globals() else VpsFilterSource".into()
    };

    format!(
        r#"import os
import sys
import vapoursynth as vs
from math import gcd

core = vs.core
core.num_threads = {threads}

RIFE_DIR = {rife_dir}
CUDA_DIR = os.path.join(RIFE_DIR, "vsmlrt-cuda")

if hasattr(os, "add_dll_directory"):
    if os.path.isdir(RIFE_DIR):
        os.add_dll_directory(RIFE_DIR)
    if os.path.isdir(CUDA_DIR):
        os.add_dll_directory(CUDA_DIR)

if not hasattr(core, "trt"):
    core.std.LoadPlugin(os.path.join(RIFE_DIR, "vstrt.dll"))
if not hasattr(core, "akarin"):
    core.std.LoadPlugin(os.path.join(RIFE_DIR, "akarin.dll"))
sys.path.append(RIFE_DIR)
from vsmlrt import RIFE, Backend

{clip_loader}

def valid_fps(value):
    try:
        fps = float(value)
    except Exception:
        return 0.0
    if 1.0 < fps < 1000.0:
        return fps
    return 0.0

container_fps_value = valid_fps(globals().get("container_fps", 0))
clip_fps = 0.0
if clip.fps_num > 0 and clip.fps_den > 0:
    clip_fps = valid_fps(clip.fps_num / clip.fps_den)
best_fps = container_fps_value or clip_fps or {fallback_fps:.4}
src_fps = best_fps
src_fps_rounded = max(1, round(src_fps))
TARGET_FPS = {target_fps}
factor = max(2, round(TARGET_FPS / src_fps_rounded))

fps_num = max(1, round(src_fps * 1000))
fps_den = 1000
fps_gcd = gcd(fps_num, fps_den) or 1
fps_num //= fps_gcd
fps_den //= fps_gcd
clip = core.std.AssumeFPS(clip, fpsnum=fps_num, fpsden=fps_den)
clip = clip.std.Cache(size=4)
input_rife = clip
PROCESS_HEIGHT = {process_height}
if PROCESS_HEIGHT and input_rife.height > PROCESS_HEIGHT:
    process_width = max(2, int(round(input_rife.width * PROCESS_HEIGHT / input_rife.height / 2) * 2))
    input_rife = input_rife.resize.Bicubic(width=process_width, height=PROCESS_HEIGHT)
input_rife = input_rife.resize.Bicubic(format=vs.RGBS, matrix_in_s="709", range_in=0)

trt_backend = Backend.TRT(
    device_id=0,
    num_streams=2,
    static_shape=False,
    fp16=True,
    use_cuda_graph=True,
    force_fp16=True,
    output_format=1,
)

smooth = RIFE(
    input_rife,
    multi=factor,
    model=46,
    backend=trt_backend,
    video_player=True,
)

if smooth.width != clip.width or smooth.height != clip.height:
    smooth = smooth.resize.Bicubic(width=clip.width, height=clip.height)
smooth = smooth.resize.Bicubic(format=vs.YUV420P8, matrix_s="709", range=0)
out_num = max(1, round(src_fps * factor * 1000))
out_den = 1000
out_gcd = gcd(out_num, out_den) or 1
out_num //= out_gcd
out_den //= out_gcd
smooth = core.std.AssumeFPS(smooth, fpsnum=out_num, fpsden=out_den)
OUTPUT_SCALE = {output_scale}
if OUTPUT_SCALE > 1:
    out_w = max(2, int(round(smooth.width * OUTPUT_SCALE / 2) * 2))
    out_h = max(2, int(round(smooth.height * OUTPUT_SCALE / 2) * 2))
    smooth = smooth.resize.Lanczos(width=out_w, height=out_h)
print("[INTERPOLATEit] rife src=%.4f factor=%d out=%d/%d" % (src_fps, factor, out_num, out_den), file=sys.stderr)
smooth.set_output()
"#,
        threads = params.threads,
        rife_dir = py_quote(&params.rife_dir),
        clip_loader = clip_loader,
        fallback_fps = fallback_fps,
        target_fps = target_fps,
        process_height = process_height,
        output_scale = params.output_scale,
    )
}

pub fn write_script_file(dir: &Path, filename: &str, params: &VpyParams) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("create script dir: {e}"))?;
    let path = dir.join(filename);
    let content = generate_vpy_script(params);
    fs::write(&path, content.as_bytes()).map_err(|e| format!("write vpy script: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_params() -> VpyParams {
        VpyParams {
            target_fps: Some(120),
            source_fps_hint: Some(29.97),
            engine: EngineMode::Motion,
            output_scale: 2.0,
            smoothness: 80,
            artifact_masking: 75,
            scene_change: 50,
            threads: 8,
            plugins64_dir: r"D:\AI\Projects\Interpolator\runtime\plugins64".into(),
            rife_dir: r"D:\AI\Projects\Interpolator\runtime\rife".into(),
            offline_source: None,
        }
    }

    #[test]
    fn generates_motion_vpy_with_escaped_paths_and_tuning() {
        let script = generate_vpy_script(&sample_params());
        assert!(script.contains("REQUESTED = 120"));
        assert!(script.contains("core.mv.Super(input_m, pel=2"));
        assert!(script.contains("blksize=8, overlap=2"));
        assert!(script.contains("mode=3"));
        assert!(script.contains("OUTPUT_SCALE = 2"));
        assert!(script.contains("D:\\\\AI\\\\Projects\\\\Interpolator\\\\runtime\\\\plugins64"));
        assert!(script.contains("smooth.set_output()"));
    }

    #[test]
    fn generates_rife_vpy_for_balanced_and_quality() {
        let mut p = sample_params();
        p.engine = EngineMode::RifeBalanced;
        let balanced = generate_vpy_script(&p);
        assert!(balanced.contains("PROCESS_HEIGHT = 720"));
        assert!(balanced.contains("Backend.TRT("));
        assert!(balanced.contains("video_player=True"));
        assert!(balanced.contains("out_den //= out_gcd"));
        assert!(!balanced.contains("out_den //= out_den"));

        p.engine = EngineMode::RifeQuality;
        let quality = generate_vpy_script(&p);
        assert!(quality.contains("PROCESS_HEIGHT = 0"));
    }

    #[test]
    fn generates_passthrough_when_target_is_none() {
        let mut p = sample_params();
        p.target_fps = None;
        let off = generate_vpy_script(&p);
        assert!(off.contains("VpsFilterSource"));
        assert!(!off.contains("BlockFPS"));
    }

    #[test]
    fn generates_offline_export_loader() {
        let mut p = sample_params();
        p.offline_source = Some(r"D:\Clips\sample.mp4".into());
        let script = generate_vpy_script(&p);
        assert!(script.contains("ffms2.Source"));
        assert!(script.contains("D:\\\\Clips\\\\sample.mp4"));
    }
}
