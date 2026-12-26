# DogCut

A free, ad-free, lightweight video editor for Windows. Native Rust. No login. No watermark. No paywall. No telemetry.

DogCut is made by Abdul Hadi Atif. It is open source under GPLv3.

## Download

Get the latest Windows build from [Releases](https://github.com/abdulhadiatif247-ux/dogcut/releases).

1. Download `DogCut-0.1.0-windows-x64.zip`.
2. Unzip it to a folder.
3. Run `DogCut.exe`. Keep `ffmpeg.exe`, `ffprobe.exe` and the `.dll` files in the same folder.

Windows may show a SmartScreen warning because this early build is not code-signed. Choose **More info**, then **Run anyway**.

## What is in phase one

- Drop video or audio files anywhere in the window, or use the Import button.
- Multi-track timeline with video and audio lanes. Add more tracks.
- Trim a clip by dragging its left or right edge.
- Split at the playhead with the Split button or `S`.
- Move clips along a track or to another compatible track.
- Delete clips.
- Snap to the playhead and to other clip edges.
- Preview with audio and clip volume.
- Undo and redo.
- Save and open `.dogcut` projects.
- Export MP4 at 720p or 1080p, 30 or 60 fps. H.264 video and AAC audio. No watermark.
- Local Performance panel with current memory, peak memory and a memory stress test.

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

Timeline: drag clips to move them. Drag a clip edge to trim it. Hold `Shift` and use the mouse wheel to scroll time.

## How DogCut stays light

- The interface is native Rust with `eframe`/`egui` and OpenGL drawing. There is no Electron, browser engine, HTML or JavaScript.
- The editing engine is a separate crate, `dogcut-core`. It has no UI code and no Windows-only code, so the Android app can reuse it later.
- Preview frames come from a small preview copy made at import time: 360p MJPEG frames at 15 fps. The preview is composited at 640 x 360. Only the frame you see is decoded.
- Audio is memory-mapped from a WAV copy and mixed on demand. Nothing loads a whole song into RAM.
- Thumbnails and preview bytes are not copied into memory. Preview decoding keeps only frame offsets.
- Full-quality export reads the original files and uses FFmpeg. No watermark filter is added.

### Memory goal

Goal: under 100 MB while editing and previewing a normal 1080p project.

This covers the editor process during editing and preview. It does not cover:

- Export. The encoder needs its own buffers. 1080p export may go over briefly. 4K export is not part of phase one and will need more.
- The memory stress test inside the Performance panel. It deliberately composites extra 720p layers. The live peak will rise while it runs.
- The FFmpeg process that prepares preview copies during import. It exits before editing starts.

To measure, open **Performance** in DogCut. It shows the current and peak working set for the app. It reads the same "Memory" number Windows Task Manager shows. It sends nothing anywhere. Run the stress test there to check headroom.

The Windows release build also runs `DogCut.exe --self-test` in GitHub Actions. That test creates a 1080p clip, prepares the preview and audio copies, composites 60 preview frames across three 1080p video tracks, mixes five audio streams, and exports both 720p and 1080p MP4 files. It writes the measured process memory to `report.txt`.

## Build from source

Requirements: Rust stable, Git, and FFmpeg/ffprobe.

```sh
cargo test -p dogcut-core
cargo build --release -p dogcut-app
```

The binary is `target/release/DogCut.exe` on Windows and `target/release/DogCut` on Linux.

Put `ffmpeg.exe` and `ffprobe.exe` next to `DogCut.exe`, or set `DOGCUT_FFMPEG_DIR` to the folder that holds them.

The GitHub Actions workflow `.github/workflows/windows.yml` downloads FFmpeg, builds the release exe, runs the self-test, makes the zip and publishes the release asset.

## Roadmap

- Phase 1: cut, trim, split, move, delete, snap, audio preview, volume, undo, save/open, 720p/1080p export.
- Phase 2: text with fonts and animation, stickers and shapes, transitions, filters and color adjust, crop and rotate, speed change, audio fades and music import, 4K export.
- Phase 3: keyframes, green screen, speed curves, automatic music ducking, faster hardware export.
- Phase 4: offline auto captions and a separate Android app that reuses `dogcut-core`.

## Project layout

- `dogcut-core`: project model, media preparation, preview compositor, audio mixer, export command builder and self-test.
- `dogcut-app`: native desktop window, timeline, panels, playback, file dialogs and settings.
- `assets`: reserved for future design assets. The current build uses the built-in egui font.

## License

DogCut is licensed under GPL-3.0-or-later. The bundled FFmpeg build is GPLv3 and includes libx264. See `LICENSE`.

DogCut has no accounts, no ads, no analytics and no network code. It only runs the local `ffmpeg` and `ffprobe` programs to read media, make previews and export.
