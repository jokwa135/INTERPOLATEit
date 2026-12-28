import type {
  AppConfig,
  BootstrapPayload,
  ExportCodec,
  ExportContainer,
  ExportJob,
  MediaProbe,
  PlaybackTelemetry,
  RuntimeDiagnostics,
} from "./types";

declare global {
  interface Window {
    __TAURI__?: {
      core: {
        invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
      };
      window: {
        getCurrentWindow: () => {
          minimize: () => Promise<void>;
          toggleMaximize: () => Promise<void>;
          close: () => Promise<void>;
          hide: () => Promise<void>;
          startDragging: () => Promise<void>;
        };
      };
    };
  }
}

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI__?.core?.invoke);
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!window.__TAURI__?.core?.invoke) {
    throw new Error("Native runtime unavailable");
  }
  return window.__TAURI__.core.invoke<T>(cmd, args);
}

export const defaultDemoBootstrap: BootstrapPayload = {
  version: "1.0.0",
  isleitConnected: true,
  display: {
    refreshHz: 144,
    width: 2560,
    height: 1440,
    label: "2560×1440 @ 144Hz",
  },
  config: {
    preset: "ultra120",
    customFps: 90,
    engine: "motion",
    upscale: "ravu-lite",
    smoothness: 72,
    artifactMasking: 60,
    sceneChange: 50,
    threads: 8,
    gpuAccel: true,
    hwDecode: "auto-safe",
    audioSync: "audio",
    deband: true,
    player: "auto",
    theme: "dark",
    shaders: [
      {
        id: "ravu-lite",
        name: "RAVU Lite",
        category: "upscale",
        enabled: true,
        order: 0,
        strength: 70,
        fileName: "ravu-lite-ar-r3.hook",
      },
      {
        id: "ravu-zoom",
        name: "RAVU Zoom",
        category: "upscale",
        enabled: false,
        order: 1,
        strength: 85,
        fileName: "ravu-zoom-ar-r3.hook",
      },
      {
        id: "sharpen",
        name: "Sharpen",
        category: "sharpen",
        enabled: true,
        order: 2,
        strength: 42,
        fileName: null,
      },
      {
        id: "deband",
        name: "Deband",
        category: "deband",
        enabled: true,
        order: 3,
        strength: 50,
        fileName: null,
      },
      {
        id: "denoise",
        name: "Denoise",
        category: "denoise",
        enabled: false,
        order: 4,
        strength: 35,
        fileName: null,
      },
    ],
    customRuntimeDir: null,
    exportOutputDir: "D:\\Exports",
    lastMedia: "D:\\Clips\\cinema_reel_24fps.mkv",
    recentMedia: ["D:\\Clips\\cinema_reel_24fps.mkv"],
  },
  runtime: {
    runtimeRoot: "D:\\AI\\Projects\\Interpolator",
    mpv: { available: true, path: "C:\\Program Files\\MPV Player\\mpv.exe", detail: "Ready" },
    mpcHc: { available: true, path: "C:\\Program Files (x86)\\K-Lite Codec Pack\\MPC-HC64\\mpc-hc64.exe", detail: "Ready" },
    vspipe: { available: true, path: "runtime\\mpv64\\VSPipe.exe", detail: "Ready" },
    vapoursynth: { available: true, path: "runtime\\mpv64\\vapoursynth.dll", detail: "Ready" },
    mvtools: { available: true, path: "runtime\\plugins64\\libmvtools.dll", detail: "Ready" },
    rife: { available: false, path: null, detail: "Optional" },
    ffmpeg: { available: true, path: "ffmpeg.exe", detail: "Ready" },
    ffprobe: { available: true, path: "ffprobe.exe", detail: "Ready" },
    shadersDir: "shaders",
    discoveredShaders: [
      { fileName: "ravu-lite-ar-r3.hook", fullPath: "shaders\\ravu-lite-ar-r3.hook", sizeBytes: 127727 },
      { fileName: "ravu-zoom-ar-r3.hook", fullPath: "shaders\\ravu-zoom-ar-r3.hook", sizeBytes: 5235444 },
    ],
    vsFilterAx: "runtime\\mpv64\\vapoursynth_filter_64.ax",
    vsscriptDll: "runtime\\mpv64\\VSScript.dll",
    mpv64Dir: "runtime\\mpv64",
    plugins64Dir: "runtime\\plugins64",
    rifeDir: null,
  },
  jobs: [
    {
      id: "demo-1",
      inputPath: "D:\\Clips\\cinema_reel_24fps.mkv",
      outputPath: "D:\\Exports\\cinema_reel_24fps_120fps.mp4",
      fileName: "cinema_reel_24fps.mkv",
      targetFps: 120,
      codec: "nvenc-hevc",
      container: "mp4",
      status: "running",
      progress: 0.68,
      speedFps: 84,
      etaSecs: 19,
      durationSecs: 62,
      error: null,
    },
    {
      id: "demo-2",
      inputPath: "D:\\Clips\\broll_pan_30fps.mp4",
      outputPath: "D:\\Exports\\broll_pan_30fps_60fps.mp4",
      fileName: "broll_pan_30fps.mp4",
      targetFps: 60,
      codec: "nvenc-h264",
      container: "mp4",
      status: "done",
      progress: 1.0,
      speedFps: 142,
      etaSecs: 0,
      durationSecs: 28,
      error: null,
    },
    {
      id: "demo-3",
      inputPath: "D:\\Clips\\anime_ep04_24fps.mkv",
      outputPath: "D:\\Exports\\anime_ep04_24fps_60fps.mkv",
      fileName: "anime_ep04_24fps.mkv",
      targetFps: 60,
      codec: "hevc",
      container: "mkv",
      status: "queued",
      progress: 0,
      speedFps: 0,
      etaSecs: null,
      durationSecs: 1420,
      error: null,
    },
  ],
};

export const api = {
  getBootstrap: async (): Promise<BootstrapPayload> => {
    if (!isTauriEnv()) return structuredClone(defaultDemoBootstrap);
    return invoke<BootstrapPayload>("get_bootstrap");
  },
  saveConfig: async (next: AppConfig): Promise<AppConfig> => {
    if (!isTauriEnv()) return next;
    return invoke<AppConfig>("save_app_config", { next });
  },
  refreshRuntime: async (): Promise<RuntimeDiagnostics> => {
    if (!isTauriEnv()) return structuredClone(defaultDemoBootstrap.runtime);
    return invoke<RuntimeDiagnostics>("refresh_runtime");
  },
  probeMedia: async (input: string): Promise<MediaProbe> => {
    if (!isTauriEnv()) {
      const name = input.split(/[\\/]/).pop() || input;
      return {
        path: input,
        fileName: name,
        isUrl: /^https?:\/\//i.test(input),
        sourceFps: 23.976,
        width: 1920,
        height: 1080,
        durationSecs: 124,
        codec: "HEVC",
      };
    }
    return invoke<MediaProbe>("probe_media_info", { input });
  },
  pickVideoFile: async (): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    return invoke<string | null>("pick_video_file");
  },
  pickVideoFiles: async (): Promise<string[]> => {
    if (!isTauriEnv()) return [];
    return invoke<string[]>("pick_video_files");
  },
  pickFolder: async (title?: string): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    return invoke<string | null>("pick_folder", { title });
  },
  launchPlayback: async (media: string): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("launch_playback", { media });
  },
  stopPlayback: async (): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("stop_playback");
  },
  getTelemetry: async (): Promise<PlaybackTelemetry> => {
    if (!isTauriEnv()) {
      return {
        active: false,
        playerName: "mpv",
        ipcConnected: false,
        mediaPath: "D:\\Clips\\cinema_reel_24fps.mkv",
        mediaTitle: "cinema_reel_24fps.mkv",
        interpolationEnabled: true,
        targetFps: 120,
        sourceFps: 23.98,
        outputFps: 119.88,
        droppedFrames: 0,
        paused: false,
        positionSecs: 42,
        durationSecs: 124,
        volume: 100,
        fullscreen: false,
        scriptPath: null,
      };
    }
    return invoke<PlaybackTelemetry>("get_telemetry");
  },
  togglePause: async (): Promise<boolean> => invoke<boolean>("player_toggle_pause"),
  toggleInterpolation: async (): Promise<boolean> => invoke<boolean>("player_toggle_interpolation"),
  seek: async (seconds: number): Promise<void> => invoke("player_seek", { seconds }),
  setVolume: async (volume: number): Promise<void> => invoke("player_set_volume", { volume }),
  toggleFullscreen: async (): Promise<void> => invoke("player_toggle_fullscreen"),
  exportEnqueue: async (req: {
    paths: string[];
    targetFps: number;
    codec: ExportCodec;
    container: ExportContainer;
    outputDir: string | null;
  }): Promise<ExportJob[]> => {
    if (!isTauriEnv()) return [];
    return invoke<ExportJob[]>("export_enqueue", { req });
  },
  exportStart: async (): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("export_start");
  },
  exportCancel: async (): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("export_cancel");
  },
  exportList: async (): Promise<ExportJob[]> => {
    if (!isTauriEnv()) return structuredClone(defaultDemoBootstrap.jobs);
    return invoke<ExportJob[]>("export_list");
  },
  exportRemove: async (id: string): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("export_remove", { id });
  },
  exportClearFinished: async (): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("export_clear_finished");
  },
  sendToShelf: async (paths: string[]): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("send_to_isleit_shelf", { paths });
  },
  openPath: async (target: string): Promise<void> => {
    if (!isTauriEnv()) return;
    await invoke("open_path", { target });
  },
  openExternalUrl: async (url: string): Promise<void> => {
    if (!isTauriEnv()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    await invoke("open_external_url", { url });
  },
  winMinimize: async () => {
    await window.__TAURI__?.window?.getCurrentWindow()?.minimize();
  },
  winMaximize: async () => {
    await window.__TAURI__?.window?.getCurrentWindow()?.toggleMaximize();
  },
  winHide: async () => {
    await window.__TAURI__?.window?.getCurrentWindow()?.hide();
  },
  winClose: async () => {
    await window.__TAURI__?.window?.getCurrentWindow()?.close();
  },
};
