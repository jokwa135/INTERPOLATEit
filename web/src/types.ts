export type FpsPreset =
  | "off"
  | "cinema48"
  | "smooth60"
  | "ultra120"
  | "display-sync"
  | "custom";

export type EngineMode =
  | "motion"
  | "rife-fast"
  | "rife-balanced"
  | "rife-quality";

export type UpscaleMode =
  | "off"
  | "vs15x"
  | "vs2x"
  | "vs4x"
  | "gpu-sharp"
  | "sharp"
  | "ravu-lite"
  | "ravu-zoom";

export type HwDecodeMode = "auto-safe" | "d3d11va-copy" | "nvdec-copy" | "off";
export type AudioSyncMode = "audio" | "display-resample" | "display-drop";
export type PlayerPreference = "auto" | "mpv" | "mpc-hc";
export type ThemeMode = "dark" | "light" | "system";
export type ShaderCategory = "upscale" | "sharpen" | "deband" | "denoise" | "custom";

export interface ShaderEntry {
  id: string;
  name: string;
  category: ShaderCategory;
  enabled: boolean;
  order: number;
  strength: number;
  fileName: string | null;
}

export interface AppConfig {
  preset: FpsPreset;
  customFps: number;
  engine: EngineMode;
  upscale: UpscaleMode;
  smoothness: number;
  artifactMasking: number;
  sceneChange: number;
  threads: number;
  gpuAccel: boolean;
  hwDecode: HwDecodeMode;
  audioSync: AudioSyncMode;
  deband: boolean;
  player: PlayerPreference;
  theme: ThemeMode;
  shaders: ShaderEntry[];
  customRuntimeDir: string | null;
  exportOutputDir: string | null;
  lastMedia: string | null;
  recentMedia: string[];
}

export interface DisplayInfo {
  refreshHz: number;
  width: number;
  height: number;
  label: string;
}

export interface ToolAvailability {
  available: boolean;
  path: string | null;
  detail: string;
}

export interface DiscoveredShader {
  fileName: string;
  fullPath: string;
  sizeBytes: number;
}

export interface RuntimeDiagnostics {
  runtimeRoot: string;
  mpv: ToolAvailability;
  mpcHc: ToolAvailability;
  vspipe: ToolAvailability;
  vapoursynth: ToolAvailability;
  mvtools: ToolAvailability;
  rife: ToolAvailability;
  ffmpeg: ToolAvailability;
  ffprobe: ToolAvailability;
  shadersDir: string | null;
  discoveredShaders: DiscoveredShader[];
  vsFilterAx: string | null;
  vsscriptDll: string | null;
  mpv64Dir: string | null;
  plugins64Dir: string | null;
  rifeDir: string | null;
}

export interface MediaProbe {
  path: string;
  fileName: string;
  isUrl: boolean;
  sourceFps: number | null;
  width: number | null;
  height: number | null;
  durationSecs: number | null;
  codec: string | null;
}

export interface PlaybackTelemetry {
  active: boolean;
  playerName: string;
  ipcConnected: boolean;
  mediaPath: string | null;
  mediaTitle: string | null;
  interpolationEnabled: boolean;
  targetFps: number | null;
  sourceFps: number | null;
  outputFps: number | null;
  droppedFrames: number;
  paused: boolean;
  positionSecs: number;
  durationSecs: number;
  volume: number;
  fullscreen: boolean;
  scriptPath: string | null;
}

export type ExportCodec = "h264" | "hevc" | "nvenc-h264" | "nvenc-hevc" | "pro-res";
export type ExportContainer = "mp4" | "mkv" | "mov";
export type ExportStatus = "queued" | "running" | "done" | "failed" | "canceled";

export interface ExportJob {
  id: string;
  inputPath: string;
  outputPath: string;
  fileName: string;
  targetFps: number;
  codec: ExportCodec;
  container: ExportContainer;
  status: ExportStatus;
  progress: number;
  speedFps: number;
  etaSecs: number | null;
  durationSecs: number | null;
  error: string | null;
}

export interface BootstrapPayload {
  version: string;
  config: AppConfig;
  display: DisplayInfo;
  runtime: RuntimeDiagnostics;
  isleitConnected: boolean;
  jobs: ExportJob[];
}

export type NavTab = "play" | "export" | "shaders" | "settings" | "about";
