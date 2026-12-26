# DogCut

A free, ad-free, lightweight video editor for Windows. Native Rust. No login. No watermark. No paywall. No telemetry. No AI features.

DogCut is made by Abdul Hadi Atif. It is open source under GPLv3.

## Download

Get the latest Windows build from [Releases](https://github.com/abdulhadiatif247-ux/dogcut/releases).

1. Download `DogCut-0.2.0-windows-x64.zip`.
2. Unzip it to a folder.
3. Run `DogCut.exe`. Keep `ffmpeg.exe`, `ffprobe.exe` and the `.dll` files in the same folder.

Windows may show a SmartScreen warning because this build is not code-signed. Choose **More info**, then **Run anyway**.

## What is in 0.2.0

### Home and new video

- The first screen is a clean home menu. It lists your saved projects and has a **New video** button.
- Click a project to open it in the editor.
- **New video** lists videos from your Videos, Desktop and Downloads folders (and videos used by your projects), plus a **New** button and **Browse files...**.
- The editor, home and new-video screens all use the same window. DogCut never opens another app window.

### Editor layout

The editor follows the CapCut layout structure, in black, white and gray tones:

- **Top bar**: Menu, DogCut logo, project name, Export button. The window icon is the DogCut dog logo.
- **Left tool column**: Media, Audio, Text, Stickers, Effects, Transitions, Captions, Filters. Every tab is a working local tool.
- **Media panel**: import box and media list with thumbnails. Click a file to add it to the timeline.
- **Preview player**: player title, timecode, play/pause, frame step and zoom controls. Click the canvas to play or pause.
- **Right inspector**: Details when no clip is selected; Video, Audio, Speed, Animation and Adjust tabs for the selected clip.
- **Bottom timeline**: toolbar row, ruler, playhead, tracks with clip thumbnails, zoom slider, snap, undo/redo, add video or audio track, fit.

Paid, cloud and AI items from CapCut are left out: no Pro, Share, AI avatars, AI clipper, EditPilot or assistant. DogCut has no AI features at all.

### Tools and features

- Import by button or drag and drop. Multi-track video and audio timeline.
- Trim a clip by dragging its left or right edge. Split at the playhead with the Split button or `S`.
- Move clips along a track or to another compatible track. Delete clips. Snap to playhead and clip edges.
- Preview with audio and clip volume. Click the canvas or press `Space` to play.
- Text, captions and stickers: placed at the playhead, shown in the preview and in the exported MP4. Text and captions are rendered in DogCut with an embedded font, so export does not need any system font or text filter. Captions are typed by hand.
- Effects: soft blur, strong blur, high contrast, soft contrast. Filters: Black & White, Noir, Bright, Soft, Vivid.
- Transitions: fade in and fade out to black at the start or end of the selected clip.
- Video tab: scale and position of the clip inside the frame.
- Audio tab: clip volume, mute, 100%, 200%.
- Speed tab: 0.25x to 4x. The clip keeps the same source frames and audio follows the speed.
- Animation tab: fade in and fade out.
- Adjust tab: brightness, contrast, saturation and blur.
- Undo and redo. Save and open `.dogcut` projects. Projects are saved to a local library shown on the home screen.
- Export MP4 with H.264 and AAC. Choose source resolution and frame rate, 1080p or 720p, 30 or 60 fps. No watermark.
- Local Performance panel with current memory, peak memory, a memory stress test and recent click handling times.

## Video quality

- **Preview**: the preview copy is built at import as 720p MJPEG at the source frame rate (capped at 30 fps), JPEG quality 2, Lanczos scaling. The preview canvas is 1280 x 720. Effects, speed, fades, transform and overlays are applied in the preview, so it matches the export.
- **Export**: DogCut reads the original files at full quality. Export keeps the source resolution and frame rate by default and does not scale when the source already matches. The encoder is H.264 (`libx264`), CRF 16, preset `medium`, profile `high`, `yuv420p`, AAC 192k audio. The filter graph stays in YUV, so color range and color matrix are not shifted.
- **Built-in quality check**: `DogCut.exe --self-test` creates a 1080p 30 fps test clip, exports it at source settings, and reports PSNR, SSIM and bitrate against the source, plus preview PSNR against a source frame. CI runs this on Windows and writes `report.txt` into the zip.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / pause |
| `S` | Split at playhead |
| `Delete` or `Backspace` | Delete selected clip |
| `Ctrl+Z` | Undo |
| `Ctrl+Shift+Z` or `Ctrl+Y` | Redo |
| `Ctrl+S` | Save project |
| `Ctrl+O` | Open project |
| `Ctrl+E` | Open Export |
| `Left` / `Right` | Step one frame |
| `Esc` | Close menu / back from New video |
| `Shift` + mouse wheel | Scroll timeline time |

Timeline: drag clips to move them. Drag a clip edge to trim it. Click the ruler and drag to move the playhead.

## How DogCut stays light

- The interface is native Rust with `eframe`/`egui` and OpenGL drawing. There is no Electron, browser engine, HTML or JavaScript.
- The editing engine is a separate crate, `dogcut-core`. It has no UI code and no Windows-only code, so the Android app can reuse it later.
- Preview frames come from the 720p preview copy. Only the frame you see is decoded, and frame offsets are kept in memory instead of the JPEG bytes.
- Thumbnails are three small 96 x 54 textures per video asset.
- Audio is memory-mapped from a WAV copy and mixed on demand. Nothing loads a whole song into RAM.
- Full-quality export reads the original files with FFmpeg. No watermark filter is added.

### Memory goal

Goal: under 100 MB while editing and previewing a normal 1080p project.

This covers the editor process during editing and preview. It does not cover:

- Export. The encoder needs its own buffers. 1080p export may go over briefly. 4K is not part of this release.
- The memory stress test inside the Performance panel. It deliberately composites extra 720p layers. The live peak will rise while it runs.
- The FFmpeg process that prepares preview copies during import. It exits before editing starts.

Open **Performance** in DogCut (Menu > Performance) to see the current and peak working set for the app. It reads the same "Memory" number Windows Task Manager shows. It sends nothing anywhere.

The Windows release build runs `DogCut.exe --self-test` in GitHub Actions. It creates a 1080p clip, prepares the preview and audio copies, composites 60 preview frames, checks preview quality, exports 720p and source-quality 1080p MP4s, checks export quality (PSNR, SSIM, bitrate, resolution and frame rate against the source), and times the main click handlers plus one headless repaint frame for each main click. The results go to `report.txt`.

## Build from source

Requirements: Rust stable, Git, and FFmpeg/ffprobe.

```sh
cargo test -p dogcut-core
cargo build --release -p dogcut-app
```

The binary is `target/release/DogCut.exe` on Windows and `target/release/DogCut` on Linux.

Put `ffmpeg.exe` and `ffprobe.exe` next to `DogCut.exe`, or set `DOGCUT_FFMPEG_DIR` to the folder that holds FFmpeg.

The GitHub Actions workflow `.github/workflows/windows.yml` downloads FFmpeg, builds the release exe, runs the self-test, makes the zip and publishes the release asset.

## Roadmap

- Phase 1 (done): import, timeline, trim, split, move, delete, snap, preview with audio, volume, undo/redo, save/open, export.
- Phase 2 (in 0.2.0): project home screen, new-video screen, CapCut-style layout, text, captions, stickers, effects, transitions, filters, speed, fades, adjust, high-quality export, logo.
- Phase 3: keyframes, green screen, faster hardware export.
- Phase 4: a separate Android app that reuses `dogcut-core`.

## Project layout

- `dogcut-core`: project model, media preparation, preview compositor, audio mixer, export command builder and self-test.
- `dogcut-app`: native desktop window, home and new-video screens, editor panels, timeline, playback, file dialogs and settings.
- `assets/logo.png`: DogCut dog logo (used in the app and as the window icon).
- `assets/Ubuntu-Light.ttf`: font used for text, captions and titles in exports. Ubuntu Font Licence 1.0. It is embedded in the app and used to render text to PNG during export.

## License

DogCut is licensed under GPL-3.0-or-later. The bundled FFmpeg build is GPLv3 and includes libx264. The embedded Ubuntu font is under the Ubuntu Font Licence 1.0. See `LICENSE`.

DogCut has no accounts, no ads, no analytics, no AI and no network code. It only runs the local `ffmpeg` and `ffprobe` programs to read media, make previews and export.
