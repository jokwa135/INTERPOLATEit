<p align="center">
  <img src="assets/interpolateit-256.png" alt="INTERPOLATEit Icon" width="112" />
</p>

<h1 align="center">INTERPOLATEit</h1>

<p align="center">
  <strong>Real-time frame interpolation and high-FPS batch rendering. Native Rust, zero Electron bloat, and live ISLEit telemetry.</strong>
</p>

<p align="center">
  <a href="https://www.jsxcreatives.com"><img src="assets/jsx-creatives-logo.png" alt="JSX Creatives" height="36" /></a>
</p>

<p align="center">
  <a href="https://github.com/jokwa135/INTERPOLATEit/releases/latest"><img src="https://img.shields.io/github/v/release/jokwa135/INTERPOLATEit?style=flat-square&color=111111" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-0078D6?style=flat-square" alt="Windows, macOS, Linux" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="MIT License" /></a>
  <a href="https://buymeacoffee.com/jokwa135"><img src="https://img.shields.io/badge/Buy_Me_a_Coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
</p>

<p align="center">
  <img src="docs/screenshots/play.png" alt="INTERPOLATEit Play View" width="760" />
</p>

**INTERPOLATEit** turns 24fps and 30fps videos into ultra-fluid 60fps, 120fps, or Display-Synced playback in real time—and renders high-FPS offline exports in batches. Built from the ground up in Rust with Tauri v2, VapourSynth motion-vector & RIFE TensorRT script generation, live MPV telemetry controls, customizable shader pipelines, and first-class integration with **ISLEit**.

<p align="center">
  <a href="https://github.com/jokwa135/INTERPOLATEit/releases/latest"><strong>Download INTERPOLATEit</strong></a>
</p>

## More Views

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/play-light.png" alt="INTERPOLATEit Play View (Light Mode)" /><br />
      <sub>Play (Light Mode)</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/export.png" alt="INTERPOLATEit Batch Export Queue" /><br />
      <sub>Batch High-FPS Export Queue</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/shaders.png" alt="INTERPOLATEit Shader Pipeline" /><br />
      <sub>Shader Pipeline</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings.png" alt="INTERPOLATEit Motion and Runtime Settings" /><br />
      <sub>Motion Tuning &amp; Runtime Diagnostics</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/about.png" alt="INTERPOLATEit About View" width="520" /><br />
  <sub>About</sub>
</p>

## Highlights

- **Real-Time Interpolation Player**: Launches local video files, folders, or stream URLs through `mpv` (or Windows `MPC-HC64` via DirectShow VapourSynth Filter) with dynamically generated `.vpy` pipelines.
- **Display Sync & Cadence Presets**: Instant switching between `Off`, `48`, `60`, `120`, automatic `Display Sync` (reads your monitor's live refresh rate), and `Custom` target FPS.
- **Live Playback Controls & Telemetry**: Connects over local MPV IPC to display live Source FPS, Output FPS, and frame drops—with instant Play/Pause, Seek, and live interpolation Bypass without restarting playback.
- **Offline High-FPS Batch Exporter**: Queue multiple clips to render permanently interpolated `MP4`, `MKV`, or `MOV` files with `H.264`, `HEVC`, `NVENC`, or `ProRes`, complete with live progress, FPS speed, ETA, cancel support, and one-click send to the ISLEit Shelf.
- **Ordered Shader Pipeline**: Toggle, tune strength, and reorder `RAVU Lite`, `RAVU Zoom`, `Sharpen`, `Deband`, and `Denoise` shaders.
- **Zero-Bloat Native Rust Core**: Small native binary, bundled **GoldmanUI** typography, carbon Dark and studio Light themes, and truthful runtime diagnostics for `mpv`, `MPC-HC`, `VapourSynth`, `Motion Core`, `FFmpeg`, and discovered shaders.

## ISLEit Integration

INTERPOLATEit integrates automatically with [ISLEit](https://github.com/jokwa135/isleit) over its local JSON-RPC 2.0 server:

- Auto-registers its drop-in plugin manifest (`%LOCALAPPDATA%\ISLEit\plugins\interpolateit.json`) with signature accent `#38BDF8`.
- Pushes live playback cards (`isleit.pushWidget`) showing your active target FPS and media title.
- Streams offline batch export progress (`isleit.activityUpdate`) and completion toasts (`isleit.toast`).
- Sends rendered high-FPS exports directly to the ISLEit Shelf (`isleit.shelfAdd`) with one click.

## Download & Install

Grab the latest release from [GitHub Releases](https://github.com/jokwa135/INTERPOLATEit/releases):

- **Windows Installer (Recommended)**: Run `INTERPOLATEit-Setup-1.0.0-x64.exe` for a per-user install with Start Menu and optional Desktop shortcut.
- **Windows Portable**: Download `interpolateit-1.0.0-win-x64.zip`, extract, and run `interpolateit.exe`.
- **macOS**: Download the `.dmg` bundle from Releases.
- **Linux**: Download the `.deb` or `.AppImage` package from Releases.

## Building & Testing

```powershell
npm install
npm run build:web
cargo test --manifest-path src-tauri/Cargo.toml
cargo build --release --manifest-path src-tauri/Cargo.toml
```

To build the Windows installer and portable ZIP (requires Inno Setup 6):

```powershell
.\installer\build-win-dist.ps1
```

## License

MIT — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Support

INTERPOLATEit is free and open-source, built by [JSX Creatives](https://www.jsxcreatives.com). Star the repo on [GitHub](https://github.com/jokwa135/INTERPOLATEit) or support development on [Buy Me a Coffee](https://buymeacoffee.com/jokwa135).
