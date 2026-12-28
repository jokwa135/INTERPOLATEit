import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Coffee,
  Film,
  FolderOpen,
  Info,
  Layers,
  Maximize2,
  Minus,
  Pause,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  RotateCw,
  Settings,
  Share2,
  SlidersHorizontal,
  Sparkles,
  Square,
  Star,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { api, defaultDemoBootstrap, isTauriEnv } from "./api";
import type {
  AppConfig,
  DisplayInfo,
  EngineMode,
  ExportCodec,
  ExportContainer,
  ExportJob,
  FpsPreset,
  MediaProbe,
  NavTab,
  PlaybackTelemetry,
  RuntimeDiagnostics,
  ThemeMode,
  UpscaleMode,
} from "./types";

function SliderControl({
  value,
  min,
  max,
  step = 1,
  label,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  onChange: (v: number) => void;
}) {
  return (
    <input
      type="range"
      className="range-slider"
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      style={
        {
          "--attr-min": min,
          "--attr-max": max,
          "--control-value": value,
        } as React.CSSProperties
      }
      onChange={(e) => onChange(Number(e.target.value))}
    />
  );
}

function formatFps(val: number | null): string {
  if (!val || !Number.isFinite(val)) return "--";
  return val % 1 === 0 ? `${val.toFixed(0)}` : `${val.toFixed(2)}`;
}

function formatEta(secs: number | null): string {
  if (secs === null || !Number.isFinite(secs)) return "--";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return m > 0 ? `${m}m ${s}s` : `${s}s`;
}

function resolveTheme(mode: ThemeMode): "dark" | "light" {
  if (mode === "light") return "light";
  if (mode === "dark") return "dark";
  return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

export function App() {
  const params = useMemo(() => new URLSearchParams(window.location.search), []);
  const initialTab = (params.get("view") as NavTab) || "play";
  const forcedTheme = params.get("theme") as ThemeMode | null;

  const [tab, setTab] = useState<NavTab>(initialTab);
  const [version, setVersion] = useState("1.0.0");
  const [config, setConfig] = useState<AppConfig>(defaultDemoBootstrap.config);
  const [display, setDisplay] = useState<DisplayInfo>(defaultDemoBootstrap.display);
  const [runtime, setRuntime] = useState<RuntimeDiagnostics>(defaultDemoBootstrap.runtime);
  const [isleitOnline, setIsleitOnline] = useState(false);

  const [mediaInput, setMediaInput] = useState("");
  const [probe, setProbe] = useState<MediaProbe | null>(null);
  const [telemetry, setTelemetry] = useState<PlaybackTelemetry | null>(null);
  const [dragging, setDragging] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [jobs, setJobs] = useState<ExportJob[]>([]);
  const [exportFps, setExportFps] = useState<number>(60);
  const [exportCodec, setExportCodec] = useState<ExportCodec>("h264");
  const [exportContainer, setExportContainer] = useState<ExportContainer>("mp4");

  useEffect(() => {
    let mounted = true;
    api.getBootstrap().then((boot) => {
      if (!mounted) return;
      setVersion(boot.version);
      const nextCfg = forcedTheme ? { ...boot.config, theme: forcedTheme } : boot.config;
      setConfig(nextCfg);
      setDisplay(boot.display);
      setRuntime(boot.runtime);
      setIsleitOnline(boot.isleitConnected);
      setJobs(boot.jobs);
      if (nextCfg.lastMedia) {
        setMediaInput(nextCfg.lastMedia);
        api.probeMedia(nextCfg.lastMedia).then((p) => {
          if (mounted) setProbe(p);
        });
      }
      if (!isTauriEnv() && params.get("demo") === "1") {
        api.getTelemetry().then((t) => {
          if (mounted) setTelemetry({ ...t, active: true });
        });
      }
    });
    return () => {
      mounted = false;
    };
  }, [forcedTheme, params]);

  useEffect(() => {
    const apply = () => {
      const resolved = resolveTheme(config.theme);
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [config.theme]);

  useEffect(() => {
    if (!isTauriEnv()) return;
    const id = window.setInterval(() => {
      api.getTelemetry().then(setTelemetry).catch(() => {});
      api.exportList().then(setJobs).catch(() => {});
    }, 850);
    return () => window.clearInterval(id);
  }, []);

  const persistConfig = (next: AppConfig) => {
    setConfig(next);
    api.saveConfig(next).catch(() => {});
  };

  const updateConfig = <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => {
    persistConfig({ ...config, [key]: value });
  };

  const targetFpsDisplay = useMemo(() => {
    switch (config.preset) {
      case "off":
        return "Off";
      case "cinema48":
        return "48";
      case "smooth60":
        return "60";
      case "ultra120":
        return "120";
      case "display-sync":
        return `${display.refreshHz}`;
      case "custom":
        return `${config.customFps}`;
    }
  }, [config.preset, config.customFps, display.refreshHz]);

  const handleBrowseVideo = async () => {
    const picked = await api.pickVideoFile();
    if (!picked) return;
    setMediaInput(picked);
    setErrorMsg(null);
    const info = await api.probeMedia(picked);
    setProbe(info);
  };

  const handleProbeInput = async (val: string) => {
    setMediaInput(val);
    setErrorMsg(null);
    if (val.trim().length > 3) {
      const info = await api.probeMedia(val);
      setProbe(info);
    }
  };

  const handleLaunch = async () => {
    setErrorMsg(null);
    setLaunching(true);
    try {
      await api.launchPlayback(mediaInput);
      const t = await api.getTelemetry();
      setTelemetry(t);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setLaunching(false);
    }
  };

  const handleStop = async () => {
    setErrorMsg(null);
    await api.stopPlayback();
    setTelemetry(null);
  };

  const handleAddExportFiles = async () => {
    const files = await api.pickVideoFiles();
    if (files.length === 0) return;
    await api.exportEnqueue({
      paths: files,
      targetFps: exportFps,
      codec: exportCodec,
      container: exportContainer,
      outputDir: config.exportOutputDir,
    });
    const list = await api.exportList();
    setJobs(list);
  };

  const handlePickExportDir = async () => {
    const dir = await api.pickFolder("Output Folder");
    if (dir) updateConfig("exportOutputDir", dir);
  };

  const handleStartExports = async () => {
    setErrorMsg(null);
    try {
      await api.exportStart();
      setJobs(await api.exportList());
    } catch (e) {
      setErrorMsg(String(e));
    }
  };

  const handleMoveShader = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= config.shaders.length) return;
    const next = [...config.shaders];
    const [item] = next.splice(index, 1);
    next.splice(target, 0, item);
    const reordered = next.map((s, i) => ({ ...s, order: i }));
    updateConfig("shaders", reordered);
  };

  const handleToggleShader = (id: string, enabled: boolean) => {
    const next = config.shaders.map((s) => (s.id === id ? { ...s, enabled } : s));
    updateConfig("shaders", next);
  };

  const handleShaderStrength = (id: string, strength: number) => {
    const next = config.shaders.map((s) => (s.id === id ? { ...s, strength } : s));
    updateConfig("shaders", next);
  };

  const handlePickRuntimeDir = async () => {
    const dir = await api.pickFolder("Runtime Folder");
    if (!dir) return;
    const next = { ...config, customRuntimeDir: dir };
    await api.saveConfig(next);
    setConfig(next);
    setRuntime(await api.refreshRuntime());
  };

  const handleRefreshRuntime = async () => {
    setRuntime(await api.refreshRuntime());
  };

  const navItems: { id: NavTab; label: string; icon: React.ReactNode }[] = [
    { id: "play", label: "Play", icon: <Play size={16} className="nav-icon" /> },
    { id: "export", label: "Export", icon: <Layers size={16} className="nav-icon" /> },
    { id: "shaders", label: "Shaders", icon: <Sparkles size={16} className="nav-icon" /> },
    { id: "settings", label: "Settings", icon: <Settings size={16} className="nav-icon" /> },
    { id: "about", label: "About", icon: <Info size={16} className="nav-icon" /> },
  ];

  const activeTitle: Record<NavTab, string> = {
    play: "Play",
    export: "Export",
    shaders: "Shaders",
    settings: "Settings",
    about: "About",
  };

  const activeRunningExports = jobs.some((j) => j.status === "running");
  const isPlaying = Boolean(telemetry?.active);

  return (
    <div className="app-shell">
      <aside className="rail">
        <div className="rail-brand" data-tauri-drag-region>
          <img src="./icon.png" alt="INTERPOLATEit" className="rail-logo" />
          <span className="rail-wordmark">INTERPOLATEit</span>
        </div>

        <nav className="rail-nav" aria-label="Primary">
          {navItems.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`nav-item ${tab === item.id ? "active" : ""}`}
              aria-current={tab === item.id ? "page" : undefined}
              onClick={() => setTab(item.id)}
            >
              {item.icon}
              <span>{item.label}</span>
            </button>
          ))}
        </nav>

        <div className="rail-spacer" />

        <div className="rail-footer">
          <button type="button" className="rail-btn" onClick={() => api.winHide()}>
            Hide
          </button>
          <button type="button" className="rail-btn" onClick={() => api.winClose()}>
            Quit
          </button>
        </div>
      </aside>

      <div className="workspace">
        <header className="topbar" data-tauri-drag-region>
          <h1 className="view-title" data-tauri-drag-region>
            {activeTitle[tab]}
          </h1>

          <div className="topbar-right">
            <span className={`isleit-pill ${isleitOnline ? "online" : ""}`}>
              <Zap size={11} />
              <span>ISLEit</span>
            </span>
            <button
              type="button"
              className="win-btn"
              aria-label="Minimize"
              onClick={() => api.winMinimize()}
            >
              <Minus size={14} />
            </button>
            <button
              type="button"
              className="win-btn"
              aria-label="Maximize"
              onClick={() => api.winMaximize()}
            >
              <Maximize2 size={13} />
            </button>
            <button
              type="button"
              className="win-btn close"
              aria-label="Close"
              onClick={() => api.winClose()}
            >
              <X size={15} />
            </button>
          </div>
        </header>

        <main className="content-scroll">
          {tab === "play" && (
            <div className="play-layout">
              <section
                className={`stage-hero ${dragging ? "dragging" : ""}`}
                onDragOver={(e) => {
                  e.preventDefault();
                  setDragging(true);
                }}
                onDragLeave={() => setDragging(false)}
                onDrop={(e) => {
                  e.preventDefault();
                  setDragging(false);
                  const file = e.dataTransfer.files?.[0] as (File & { path?: string }) | undefined;
                  if (file?.path) handleProbeInput(file.path);
                }}
              >
                <div className="stage-top">
                  <div className="stage-media-meta">
                    <div className="stage-badge-icon">
                      <Film size={20} />
                    </div>
                    <div style={{ minWidth: 0 }}>
                      <div className="stage-file-name">
                        {probe?.fileName || "No Media"}
                      </div>
                      <div className="stage-tags">
                        {probe?.width && probe?.height && (
                          <span className="meta-chip">
                            {probe.width}×{probe.height}
                          </span>
                        )}
                        {probe?.codec && <span className="meta-chip">{probe.codec}</span>}
                        {probe?.sourceFps && (
                          <span className="meta-chip">{formatFps(probe.sourceFps)} FPS</span>
                        )}
                        <span className="meta-chip accent">{display.refreshHz}Hz</span>
                      </div>
                    </div>
                  </div>
                </div>

                <div className="input-row">
                  <input
                    type="text"
                    className="text-input"
                    placeholder="Video path or URL"
                    value={mediaInput}
                    onChange={(e) => handleProbeInput(e.target.value)}
                  />
                  <button type="button" className="btn" onClick={handleBrowseVideo}>
                    <FolderOpen size={15} />
                    <span>Browse</span>
                  </button>
                </div>
              </section>

              <section className="control-band">
                <div className="control-row">
                  <span className="row-label">Target FPS</span>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <div className="segmented" role="radiogroup" aria-label="Target FPS">
                      {(
                        [
                          ["off", "Off"],
                          ["cinema48", "48"],
                          ["smooth60", "60"],
                          ["ultra120", "120"],
                          ["display-sync", "Sync"],
                          ["custom", "Custom"],
                        ] as [FpsPreset, string][]
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className={`seg-btn ${config.preset === id ? "active" : ""}`}
                          onClick={() => updateConfig("preset", id)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                    {config.preset === "custom" && (
                      <input
                        type="number"
                        className="fps-inline-num"
                        aria-label="Custom FPS"
                        min={24}
                        max={360}
                        value={config.customFps}
                        onChange={(e) => updateConfig("customFps", Number(e.target.value) || 60)}
                      />
                    )}
                  </div>
                </div>

                <div className="control-row">
                  <span className="row-label">Engine</span>
                  <div className="segmented" role="radiogroup" aria-label="Engine">
                    {(
                      [
                        ["motion", "Motion"],
                        ["rife-fast", "Fast"],
                        ["rife-balanced", "Balanced"],
                        ["rife-quality", "Quality"],
                      ] as [EngineMode, string][]
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        type="button"
                        className={`seg-btn ${config.engine === id ? "active" : ""}`}
                        onClick={() => updateConfig("engine", id)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="control-row">
                  <span className="row-label">Upscale</span>
                  <select
                    className="select-box"
                    aria-label="Upscale"
                    value={config.upscale}
                    onChange={(e) => updateConfig("upscale", e.target.value as UpscaleMode)}
                  >
                    <option value="off">Off</option>
                    <option value="vs15x">1.5×</option>
                    <option value="vs2x">2× 4K</option>
                    <option value="vs4x">4× 8K</option>
                    <option value="gpu-sharp">GPU Sharp</option>
                    <option value="sharp">Sharpen</option>
                    <option value="ravu-lite">RAVU Lite</option>
                    <option value="ravu-zoom">RAVU Zoom</option>
                  </select>
                </div>
              </section>

              <section className="telemetry-strip">
                <div className="telemetry-cell">
                  <span className="tel-k">Source</span>
                  <span className="tel-v">
                    {formatFps(telemetry?.sourceFps ?? probe?.sourceFps ?? null)} FPS
                  </span>
                </div>
                <div className="telemetry-cell">
                  <span className="tel-k">Output</span>
                  <span className="tel-v accent">
                    {isPlaying
                      ? `${formatFps(telemetry?.outputFps ?? telemetry?.targetFps ?? null)} FPS`
                      : `${targetFpsDisplay}${targetFpsDisplay === "Off" ? "" : " FPS"}`}
                  </span>
                </div>
                <div className="telemetry-cell">
                  <span className="tel-k">Drops</span>
                  <span className="tel-v">{telemetry?.droppedFrames ?? 0}</span>
                </div>
                <div className="telemetry-cell">
                  <span className="tel-k">Status</span>
                  <span className="tel-v">
                    {isPlaying ? (telemetry?.paused ? "Paused" : "Live") : "Ready"}
                  </span>
                </div>
              </section>

              {errorMsg && <div className="error-line">{errorMsg}</div>}

              <div className="action-footer">
                <div className="transport-group">
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!isPlaying}
                    onClick={() => api.togglePause().catch(() => {})}
                  >
                    {telemetry?.paused ? <Play size={13} /> : <Pause size={13} />}
                    <span>{telemetry?.paused ? "Resume" : "Pause"}</span>
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!isPlaying}
                    onClick={() => api.toggleInterpolation().catch(() => {})}
                  >
                    <SlidersHorizontal size={13} />
                    <span>{telemetry?.interpolationEnabled ? "Bypass" : "Enable"}</span>
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!isPlaying}
                    aria-label="Seek back"
                    onClick={() => api.seek(-10).catch(() => {})}
                  >
                    <RotateCcw size={13} />
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!isPlaying}
                    aria-label="Seek forward"
                    onClick={() => api.seek(10).catch(() => {})}
                  >
                    <RotateCw size={13} />
                  </button>
                </div>

                {isPlaying ? (
                  <button
                    type="button"
                    className="btn btn-danger launch-cta"
                    onClick={handleStop}
                  >
                    <Square size={15} />
                    <span>Stop</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn btn-primary launch-cta"
                    disabled={launching || !mediaInput.trim()}
                    onClick={handleLaunch}
                  >
                    <Play size={15} />
                    <span>Launch</span>
                  </button>
                )}
              </div>
            </div>
          )}

          {tab === "export" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div className="export-toolbar">
                <button type="button" className="btn" onClick={handleAddExportFiles}>
                  <Plus size={15} />
                  <span>Add Videos</span>
                </button>
                <button type="button" className="btn" onClick={handlePickExportDir}>
                  <FolderOpen size={15} />
                  <span>Output</span>
                </button>

                <div className="segmented" role="radiogroup" aria-label="Export FPS">
                  {[48, 60, 120].map((fps) => (
                    <button
                      key={fps}
                      type="button"
                      className={`seg-btn ${exportFps === fps ? "active" : ""}`}
                      onClick={() => setExportFps(fps)}
                    >
                      {fps}
                    </button>
                  ))}
                </div>

                <select
                  className="select-box"
                  aria-label="Codec"
                  style={{ minWidth: 120 }}
                  value={exportCodec}
                  onChange={(e) => setExportCodec(e.target.value as ExportCodec)}
                >
                  <option value="h264">H.264</option>
                  <option value="hevc">HEVC</option>
                  <option value="nvenc-h264">NVENC H.264</option>
                  <option value="nvenc-hevc">NVENC HEVC</option>
                  <option value="pro-res">ProRes</option>
                </select>

                <select
                  className="select-box"
                  aria-label="Container"
                  style={{ minWidth: 84 }}
                  value={exportContainer}
                  onChange={(e) => setExportContainer(e.target.value as ExportContainer)}
                >
                  <option value="mp4">MP4</option>
                  <option value="mkv">MKV</option>
                  <option value="mov">MOV</option>
                </select>

                <div style={{ flex: 1 }} />

                {activeRunningExports ? (
                  <button
                    type="button"
                    className="btn btn-danger"
                    onClick={() => api.exportCancel()}
                  >
                    <Square size={14} />
                    <span>Cancel</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={!jobs.some((j) => j.status === "queued")}
                    onClick={handleStartExports}
                  >
                    <Play size={14} />
                    <span>Start</span>
                  </button>
                )}
              </div>

              {errorMsg && <div className="error-line">{errorMsg}</div>}

              {jobs.length === 0 ? (
                <div className="empty-stage">
                  <Layers size={28} />
                  <span>Queue Empty</span>
                </div>
              ) : (
                <div className="export-list">
                  {jobs.map((job) => {
                    const pct = Math.round(job.progress * 100);
                    return (
                      <div key={job.id} className="export-item">
                        <div className="export-item-main">
                          <div className="export-item-head">
                            <span className="export-filename">{job.fileName}</span>
                            <span className="meta-chip accent">{job.targetFps} FPS</span>
                            <span className="meta-chip">{job.container.toUpperCase()}</span>
                            <span className="meta-chip">
                              {job.status === "running"
                                ? `${pct}% · ${formatEta(job.etaSecs)}`
                                : job.status.toUpperCase()}
                            </span>
                          </div>
                          <progress
                            className="export-progress"
                            aria-label={job.fileName}
                            max={1}
                            value={job.progress}
                          />
                        </div>

                        <div className="export-actions">
                          {job.status === "done" && (
                            <>
                              <button
                                type="button"
                                className="btn btn-sm"
                                onClick={() => api.openPath(job.outputPath)}
                              >
                                <FolderOpen size={13} />
                                <span>Folder</span>
                              </button>
                              <button
                                type="button"
                                className="btn btn-sm"
                                onClick={() => api.sendToShelf([job.outputPath]).catch(() => {})}
                              >
                                <Share2 size={13} />
                                <span>Shelf</span>
                              </button>
                            </>
                          )}
                          {job.status !== "running" && (
                            <button
                              type="button"
                              className="btn btn-sm"
                              aria-label="Remove"
                              onClick={async () => {
                                await api.exportRemove(job.id);
                                setJobs(await api.exportList());
                              }}
                            >
                              <Trash2 size={13} />
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {tab === "shaders" && (
            <div className="shader-list">
              {config.shaders.map((shader, idx) => (
                <div key={shader.id} className="shader-row">
                  <div className="shader-left">
                    <span className="shader-name">{shader.name}</span>
                    <span className="meta-chip">{shader.category}</span>
                  </div>

                  <div className="shader-right">
                    {(shader.category === "sharpen" || shader.category === "denoise") && (
                      <div className="slider-pair">
                        <SliderControl
                          label={shader.name}
                          min={0}
                          max={100}
                          value={shader.strength}
                          onChange={(v) => handleShaderStrength(shader.id, v)}
                        />
                        <span className="slider-num">{shader.strength}%</span>
                      </div>
                    )}

                    <button
                      type="button"
                      className="btn btn-sm"
                      aria-label="Move up"
                      disabled={idx === 0}
                      onClick={() => handleMoveShader(idx, -1)}
                    >
                      <ArrowUp size={13} />
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      aria-label="Move down"
                      disabled={idx === config.shaders.length - 1}
                      onClick={() => handleMoveShader(idx, 1)}
                    >
                      <ArrowDown size={13} />
                    </button>

                    <label className="switch-wrap">
                      <input
                        type="checkbox"
                        aria-label={shader.name}
                        checked={shader.enabled}
                        onChange={(e) => handleToggleShader(shader.id, e.target.checked)}
                      />
                    </label>
                  </div>
                </div>
              ))}
            </div>
          )}

          {tab === "settings" && (
            <div>
              <section className="settings-section">
                <div className="section-heading">Motion</div>
                <div className="control-band">
                  <div className="control-row">
                    <span className="row-label">Smoothness</span>
                    <div className="slider-pair">
                      <SliderControl
                        label="Smoothness"
                        min={0}
                        max={100}
                        value={config.smoothness}
                        onChange={(v) => updateConfig("smoothness", v)}
                      />
                      <span className="slider-num">{config.smoothness}</span>
                    </div>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Artifact Mask</span>
                    <div className="slider-pair">
                      <SliderControl
                        label="Artifact Mask"
                        min={0}
                        max={100}
                        value={config.artifactMasking}
                        onChange={(v) => updateConfig("artifactMasking", v)}
                      />
                      <span className="slider-num">{config.artifactMasking}</span>
                    </div>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Scene Cut</span>
                    <div className="slider-pair">
                      <SliderControl
                        label="Scene Cut"
                        min={0}
                        max={100}
                        value={config.sceneChange}
                        onChange={(v) => updateConfig("sceneChange", v)}
                      />
                      <span className="slider-num">{config.sceneChange}</span>
                    </div>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Threads</span>
                    <div className="slider-pair">
                      <SliderControl
                        label="Threads"
                        min={1}
                        max={32}
                        value={config.threads}
                        onChange={(v) => updateConfig("threads", v)}
                      />
                      <span className="slider-num">{config.threads}</span>
                    </div>
                  </div>
                </div>
              </section>

              <section className="settings-section">
                <div className="section-heading">Playback</div>
                <div className="control-band">
                  <div className="control-row">
                    <span className="row-label">Player</span>
                    <div className="segmented">
                      {(
                        [
                          ["auto", "Auto"],
                          ["mpv", "mpv"],
                          ["mpc-hc", "MPC-HC"],
                        ] as const
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className={`seg-btn ${config.player === id ? "active" : ""}`}
                          onClick={() => updateConfig("player", id)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Decode</span>
                    <select
                      className="select-box"
                      aria-label="Decode"
                      value={config.hwDecode}
                      onChange={(e) =>
                        updateConfig("hwDecode", e.target.value as AppConfig["hwDecode"])
                      }
                    >
                      <option value="auto-safe">Auto</option>
                      <option value="d3d11va-copy">D3D11</option>
                      <option value="nvdec-copy">NVDEC</option>
                      <option value="off">CPU</option>
                    </select>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Audio Sync</span>
                    <div className="segmented">
                      {(
                        [
                          ["audio", "Audio"],
                          ["display-resample", "Resample"],
                          ["display-drop", "Drop"],
                        ] as const
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className={`seg-btn ${config.audioSync === id ? "active" : ""}`}
                          onClick={() => updateConfig("audioSync", id)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="control-row">
                    <span className="row-label">Theme</span>
                    <div className="segmented">
                      {(
                        [
                          ["dark", "Dark"],
                          ["light", "Light"],
                          ["system", "System"],
                        ] as const
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className={`seg-btn ${config.theme === id ? "active" : ""}`}
                          onClick={() => updateConfig("theme", id)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </section>

              <section className="settings-section">
                <div className="section-heading">Runtime</div>
                <div className="runtime-grid">
                  {[
                    { name: "mpv", tool: runtime.mpv },
                    { name: "MPC-HC", tool: runtime.mpcHc },
                    { name: "VapourSynth", tool: runtime.vapoursynth },
                    { name: "Motion Core", tool: runtime.mvtools },
                    { name: "FFmpeg", tool: runtime.ffmpeg },
                    {
                      name: "Shaders",
                      tool: {
                        available: runtime.discoveredShaders.length > 0,
                        detail: `${runtime.discoveredShaders.length} Loaded`,
                        path: runtime.shadersDir,
                      },
                    },
                  ].map((item) => (
                    <div key={item.name} className="runtime-tile">
                      <span className="runtime-name">{item.name}</span>
                      <span
                        className={`runtime-badge ${
                          item.tool.available
                            ? "ok"
                            : item.tool.detail === "Optional"
                              ? "warn"
                              : "miss"
                        }`}
                      >
                        {item.tool.detail}
                      </span>
                    </div>
                  ))}
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  <button type="button" className="btn btn-sm" onClick={handlePickRuntimeDir}>
                    <FolderOpen size={13} />
                    <span>Folder</span>
                  </button>
                  <button type="button" className="btn btn-sm" onClick={handleRefreshRuntime}>
                    <RefreshCw size={13} />
                    <span>Refresh</span>
                  </button>
                </div>
              </section>
            </div>
          )}

          {tab === "about" && (
            <div className="about-layout">
              <div className="about-hero">
                <div className="about-icon-frame">
                  <img src="./icon.png" alt="INTERPOLATEit" />
                </div>
                <div>
                  <div className="about-app-name">INTERPOLATEit</div>
                  <div className="about-app-version">v{version}</div>
                </div>
              </div>

              <div className="about-rows">
                <div className="about-row">
                  <span className="about-row-key">Version</span>
                  <span className="about-row-val">v{version}</span>
                </div>
                <div className="about-row">
                  <span className="about-row-key">Author</span>
                  <span className="about-row-val">jokwa135</span>
                </div>
                <div className="about-row">
                  <span className="about-row-key">License</span>
                  <span className="about-row-val">MIT</span>
                </div>
                <div className="about-row">
                  <span className="about-row-key">Source</span>
                  <span className="about-row-val">github.com/jokwa135/INTERPOLATEit</span>
                </div>
              </div>

              <div className="about-cta-row">
                <button
                  type="button"
                  className="about-pill-btn"
                  onClick={() =>
                    api.openExternalUrl("https://github.com/jokwa135/INTERPOLATEit")
                  }
                >
                  <Star size={15} className="star-accent" />
                  <span>Star on GitHub</span>
                </button>
                <button
                  type="button"
                  className="about-pill-btn"
                  onClick={() => api.openExternalUrl("https://buymeacoffee.com/jokwa135")}
                >
                  <Coffee size={15} className="coffee-accent" />
                  <span>Buy Me a Coffee</span>
                </button>
              </div>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
