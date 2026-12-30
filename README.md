# DogCut

A free, ad-free, lightweight video editor for Windows. Native Rust. No login. No watermark. No paywall. No telemetry. No AI features.

DogCut is made by Abdul Hadi Atif. It is open source under GPLv3.

## Download

Get the latest Windows build from [Releases](https://github.com/abdulhadiatif247-ux/dogcut/releases).

1. Download `DogCut-0.4.26-windows-x64.zip`.
2. Unzip it to a folder.
3. Run `DogCut.exe`. Keep `ffmpeg.exe`, `ffprobe.exe` and the `.dll` files in the same folder.

Windows may show a SmartScreen warning because this build is not code-signed. Choose **More info**, then **Run anyway**.

## What is in 0.4.26

- Export dialog: two columns now. The left column holds format, codec, encoder, resolution, frame rate and speed. The right column holds presets, quality and bitrate, and saving a preset. Finished export options sit in a short scroll area with a fixed footer, so the "Choose file and export" button and the estimated size are always visible at 1600x900.
- Scroll bars: the theme now uses a 12 px solid scroll bar with a light track (24% at rest, 44% while active) instead of the thin floating 8 px bar. Panels still keep the same width.
- Text style grid: tiles are taller (90 px, 54 px preview) and the style name is written under each tile in full, wrapped to two lines when needed. Long single words still get "...", but names like "Classic White" now show in full.
- Screenshots regenerated in docs/shots and the changed panels were checked by eye.

## What is in 0.4.25

- Font chip: the "System font" row in the Text tab now draws its chip inside the row. Long font names are cut with "..." to fit and never pass the panel edge. The full name shows on hover.
- Export dialog: it is now 560 px wide with 22 px side padding and more space between groups. Preset chips and size boxes fit on single rows, so the dialog is shorter and easier to read.
- Right inspector: 14 px side padding, 12 px bottom padding, a slim scroll bar that is always visible, and an 18 px gap after the last row so the bottom control can scroll fully into view. Value boxes no longer sit on the edge.
- Text style grid: now 4 larger tiles per row instead of 6. Each tile has the style name written under it. Tiles are 54 px tall with name text below; the full name shows on hover.
- Screenshots: the tour is regenerated in docs/shots and the changed panels were checked by eye.

## What is in 0.4.24

- Full screenshot tour: the screenshot test now renders 31 real app surfaces into docs/shots: home, editor with timeline, Effects, Transitions, Filters, Stickers, Adjust, Speed, Masks, Background removal, Keyframes, Animation, Auto captions, Text basic, full Text style grid, Export, ratio menu, keyboard shortcuts, clip right-click menu, empty timeline menu, home card menu, Project Settings and the four themes. The test clock now moves forward between frames, so popups and dialogs fade in fully before the shot instead of looking see-through.
- Text colour row: the Text tab now shows one small colour swatch on the right of the Color, Stroke, Background, Glow and Shadow rows. Click it to open the colour picker. Before, the stock picker button was wide and the row showed two swatches.
- Filters panel: removed the second "All" chip. Category chips now match the other panels.
- Font row width: the horizontal font chip row is now clamped to the panel width, so right-aligned rows in the Text tab stay inside the panel.
- Tests: clippy with -D warnings, all unit tests, and the self-test click timing rows still pass.

## What is in 0.4.23

- Text style search: the Text tab (Basic) now has a "Search styles" box above the 36 preset style tiles. Type part of a style name, like Neon or Gold, to show only those tiles. If no style matches, it says so.
- Self-test: style search is added to the click timing checks.

## What is in 0.4.22

- Looks search: the Filters panel now has a search box above the category chips, like Stickers, Effects and Transitions. Type part of a look name to filter the tiles.
- Empty search messages: the Effects and Filters panels now say "No effect matches this name." or "No look matches this name." when a search finds nothing. Before, the grid was just empty.
- Self-test: the filters search is added to the click timing checks.

## What is in 0.4.21

- Transitions search: the Transitions panel has a search box above the category chips. Type part of a transition name to filter the tiles. If nothing matches, the panel says so.
- Click timing checks in the self-test: the app's own self-test now times every control added from 0.4.15 to 0.4.20 and one repaint frame: select all clips, zoom in and out keys, zoom to selected clip, zoom to fit, full screen preview toggle, In and Out points, the ratio menu, 4:3, 3:4 and 21:9 canvas changes, the trim to playhead menu action, effects search, transition search, Apply to all joins, home search and home sort. The Windows build fails if any of these takes 500 ms or more.
- Refactor: Apply to all joins is now one app method, so the button and the timing check run the same code.

## What is in 0.4.20

- Zoom keys: press = to zoom the timeline in and - to zoom it out around the playhead. Press Z to zoom to the selected clip or clips, with a small margin. Press Shift+Z to fit the whole project. The shortcut help panel lists the three new rows.
- Tests: a new unit test checks that zoom to selected clip puts the clip on screen near both edges and that an empty selection leaves the zoom alone.

## What is in 0.4.19

- More canvas ratios: the ratio menu on the player now has seven presets: 16:9, 9:16, 1:1, 4:5, 4:3, 3:4 and 21:9. Each one shows its own small canvas glyph. Preview, export sizes and project saving follow the chosen ratio.
- Project settings presets: 1440x1080 (4:3), 1080x1440 (3:4) and 2520x1080 (21:9) are new preset chips. Typing a custom width and height picks the closest ratio from all seven.
- Tests: new checks cover the canvas size for the three new ratios at 1080p and 720p.

## What is in 0.4.18

- Apply transition to all joins: in the Transitions panel, with a transition on the selected join, click Apply to all joins. Every join on the main video track gets the same transition and duration in one click. Undo brings it back.
- Effect search: the Effects panel has a search box above the category chips. Type part of an effect name to filter the 72 tiles.
- Empty timeline menu: right-click on empty timeline space for Paste at playhead, Select all clips, Add marker at playhead, Clear In and Out points and Zoom to fit project.

## What is in 0.4.17

- Trim to playhead: right-click a clip for Trim start to playhead and Trim end to playhead, or select a clip and press Q (trim start) or W (trim end). The clip is cut at the playhead and the other side is removed, like CapCut. Speed and trim stay in sync. Undo brings it back.
- Timeline auto-scroll: while you drag a clip, the timeline scrolls left or right when the pointer comes near an edge, so you can move clips across a long project in one drag.
- Tests: a new unit test checks trim to playhead with speed, edge refusal and undo.

## What is in 0.4.16

- Home search and sort: a search box above the project cards finds a project by its name or file name. The Sort button cycles Newest, Name A-Z and Longest. If nothing matches, the home screen says so.
- Video clip waveforms: tall video clips that have sound now show a thin real waveform strip along the bottom edge, drawn from the audio copy and following trims, speed and reverse. You can see where the sound is before you cut.
- Select all: Ctrl+A selects every clip on unlocked tracks. Copy, move or delete them together. The shortcut help panel lists it.

## What is in 0.4.15

- Real audio waveforms: audio clips on the timeline now draw the real sound shape from the audio copy instead of sample bars. The bars follow trimming, speed changes and reverse, so the wave matches what plays at that point of the clip.
- Full screen preview: the full screen button in the player strip (or the F key) shows the preview on a black screen fitted to the canvas. Click to play or pause. Click the X or press Esc to exit.
- GIF export: the Export window has a GIF button next to the PNG frame and MP3 audio buttons. It writes a 480 px wide GIF at 15 fps, up to 8 seconds from the start (or the In and Out range when Range only is on). Effects, text, stickers, filters and transitions are in the GIF.
- Keyboard: I and O set the In and Out points at the playhead. Ctrl + mouse wheel zooms the timeline around the pointer. The shortcut help panel lists the new keys.

## What is in 0.4.14

- Export presets and quality: the Export window has a preset row with YouTube 1080p, YouTube 4K, Shorts / Reels 1080x1920, WhatsApp small and Custom. A preset fills width, height, frame rate, target bitrate and CRF in one click. Width, height and FPS can be typed or dragged. Quality has a target bitrate slider in Mbps and a CRF slider. The encoder picker lists Auto and only the encoders this PC supports: software x264, software x265 when present, and hardware NVENC, QSV or AMF when the test encode works. The window says which encoders were found, and shows the estimated file size before export. Custom presets can be saved, loaded and deleted.
- Missing media relink: when a project opens with moved or deleted files, one small window lists them and does not block the rest of the project. For each file use Locate, Locate folder (searches a folder and its subfolders for the same file name) or Skip. Relink all found searches the old and project folders at once. Clips reconnect with all trims, effects and keyframes kept.
- Track heights, clip colours, clip names: drag the bottom edge of a timeline track to make it taller or shorter; double-click the edge to reset. Right-click a clip for the CapCut label colours (red, orange, yellow, green, blue, purple, pink, grey and none), drawn on the clip body and trim handles. Rename a clip from the right-click menu or the inspector. The new name shows on the clip and in the inspector.
- Auto enhance: one button in the Adjust tab analyses the clip with plain maths (brightness histogram, contrast, white balance, saturation, sharpness and audio level) and sets brightness, contrast, saturation, temperature, sharpen and audio gain. Undo auto enhance puts the previous values back. No AI.

## What is in 0.4.12

- Media library: Import folder adds every video, photo and audio file in a folder to the media library. The media panel has a search box, a Favorites star on every card with an All/Favorites filter, and sort by Name, Date or Length. Each video card shows a small filmstrip of frames.
- Replace clip: right-click a clip on the timeline and pick Replace clip. Pick a new video, photo or audio file. The clip keeps its place, length, trims, speed, keyframes, animation, filters and effects, and the new file is used from the start.
- Beat markers: select an audio clip, open the Audio tab and click Detect beats. Plain math finds the beats in the sound and puts blue B flags on the ruler. Turn on the B button on the timeline to snap clips and the playhead to beat markers.
- Batch export: set In and Out points on the timeline and click + Add range to keep several ranges. The Export window lists them, lets you remove one, and Export all ranges to folder writes name_01.mp4, name_02.mp4 and so on in one folder.
- Project templates: Save template in the top bar keeps the tracks, text styles, transitions and settings but clears the media paths. Templates show as cards on the start screen. Click a template card to start a new project; DogCut asks for the media files again and links them by file name.

## What is in 0.4.11

- Keyframe easing: each clip keyframe has an easing choice: Linear, Ease in, Ease out, Ease in and out, and Hold. Right-click a diamond on the timeline to pick it. A small curve icon marks eased diamonds. Preview and export use the choice, and the project saves it.
- Drag on the preview: with a clip selected, the preview shows a thin outline with corner handles and a rotate handle at the top. Drag inside to move, drag a corner to scale, drag the top handle to rotate. The values go into Position, Scale and Rotation fields, so keyframes still work.
- Text panel: a font row with nine fonts stored in the app files, plus Letter spacing, Line spacing, Stroke width and colour, Background box colour and padding, and Align left, centre and right. The 36 presets still work.
- Sound effects: Whoosh, Pop, Click, Riser, Impact, Boom, Camera shutter, Twinkle, Buzzer and Typing. Each is made by code, has a short preview play button, and clicking it adds a short audio clip at the playhead on a free audio track.

## What is in 0.4.10

- Audio mixer: the Mixer icon opens a small panel with one strip per audio track (name, Mute, Solo, Volume slider, live level bar) and a Master strip with volume and a LUFS loudness readout. Values save in the project and the export follows them.
- Timeline selection and ripple: drag a box on empty timeline space to select several clips, then move, delete or copy them together. Ripple delete removes a clip and closes the gap. Markers: press M or use the flag button to add a marker at the playhead; flags show on the ruler, click to jump, right-click to delete. Markers save with the project.
- Project settings: the Settings icon opens a small panel with resolution presets (1080x1920, 1920x1080, 1080x1080, 720x1280, 1280x720 and Custom), frame rate 24, 25, 30, 50, 60, and background colour. Canvas, preview and export use them.
- Video tools in the clip inspector: Stabilize (plain math motion smoothing, strength slider) and Sharpen (amount slider). Both show in the preview and the export.

## What is in 0.4.9

- **Split screen layouts.** The Layout tab has seven code-drawn tiles: 2 side by side, 2 stacked, 3 up, 3 down, 1 big + 2 small, 4 grid and 6 grid. Pick one and DogCut takes the video clips from the selected clip (or the playhead) forward, lines them up in equal boxes with thin separators, keeps the first clip on the main track and puts the others on video tracks above. Each box keeps its own Fit or Fill setting in the Video tab. Preview and export use the same box math and separators.
- **More stickers.** Two new code-drawn stickers join the Stickers panel: Underline and Sparks. All 130 stickers still support Size, Rotation, Opacity, Colour, In/Out/Loop animations and keyframes.
- **Audio tools.** The Audio tab now has an Equalizer section with Bass, Mid and Treble sliders, a Normalize loudness button and the Noise reduction strength slider. The current EQ values and Normalize state show in the Audio tab. Preview and export follow them: mid is an FFmpeg 1200 Hz equalizer band, Normalize uses `loudnorm` in export and a plain peak gain in preview.
- **Record voiceover.** Click the microphone icon on the timeline to record from the default Windows microphone. A live level meter and a Stop button appear next to it. Recording keeps running while the video plays, so you can talk over it. On Stop the new WAV is added to the project as an audio clip at the playhead on a free audio track.
- **Export frame, audio and range.** The Export window has three icon buttons next to the normal Export button: PNG frame (saves the preview picture at the playhead), MP3 audio (exports the mixed sound with LAME at 192k) and Range only. On the timeline, the left and right arrow buttons set the In and Out points at the playhead; with Range only on, the MP4, MP3 and PNG export uses that part. The range and its length show in the Export window.
- **Tests.** New unit tests cover the layout boxes, range slicing, Mid/Normalize audio filters, and applying a layout to three clips. Clippy with -D warnings and all tests pass.

## What is in 0.4.8

- **Transitions on joins.** The Transitions panel is a grid of 61 tiles. Favorites starts with Fade, Dissolve, White Flash, Black Flash, Slide Left, Slide Right, Slide Up, Slide Down, Zoom In, Zoom Out, Circle and Rotate. Click the join between two clips on the timeline (or select the second clip) and click a tile, or drag the tile onto the join. A small icon and the transition name sit on the join, and the Duration slider goes from 0.1 to 1.5 seconds. Preview and export use the same transition, centred on the cut.
- **Speed curves.** In the Speed tab, Off, Montage, Hero (slow, fast, slow), Bullet (very slow around the middle), Jump (fast then normal) and Custom sit above a live graph. Custom has 3, 4 or 5 points you drag up or down. A thin blue line on the clip shows the curve. Speed curves keep the pitch normal by default, and the exported video and audio follow the same curve.
- **Detach / Extract audio.** Right-click a video clip that has sound and choose Detach audio (also listed as Extract audio). A new audio clip appears on an audio track below with the same volume, volume keys, fades, Ducking, speed curve and audio effects. The video clip is left silent. Add a new audio track if no audio track is free.
- **Copy and paste clip settings.** Right-click a clip, choose Copy settings, then right-click another clip and choose Paste settings. Video, Speed, Animation, Adjust, Mask and Remove colour values are copied. Timing, audio and transitions stay with each clip.
- **My presets for text.** Right-click a text clip on the timeline and choose Save as my preset. The Text > Style tab gets a My presets row. Click a saved preset to apply that style to the current text block and keep its words, time and place.

## What is in 0.4.7

- **Clip keyframes.** Every video and photo clip has a Keyframe tab in the inspector. Move the playhead over the clip, click the diamond to add a keyframe, then change Position X, Position Y, Scale, Rotation or Opacity. The values change in a straight line between keyframes and hold before the first and after the last. A small diamond row appears under the clip on the timeline: click a diamond to jump to it, drag it to move the keyframe in time, right-click it to delete it. Preview, audio mixer and export use the same interpolation.
- **Masks on the preview.** The Mask option under Video has Rectangle, Circle, Linear and Heart shapes (plus the older shapes) with Feather. The active mask shows an outline and four corner handles on the preview: drag inside to move it, drag a corner to resize it. Pixels outside the mask become transparent, so the track below shows through. Preview and export use the same mask.
- **Remove colour (chroma key).** The Video tab now shows Remove colour: click Pick colour and click the green or blue background on the preview, then adjust Similarity and Smoothness (plus Shrink edge and Spill) until it disappears. Works on plain math, no AI, and the preview matches the export.
- **Volume keyframes and Ducking.** In the Audio tab for any clip with sound, Volume has diamond keyframe controls. Add a keyframe at the playhead and change Volume percent at another time; a pale line on the clip shows the volume curve. Turn on Ducking once to drop that clip to 25 percent while a voice clip plays under it. Fade in and Fade out stay in the same tab.
- **Tests.** New unit tests cover keyframe interpolation, volume keyframes and Ducking gain, and the export filters for keyframed motion and ducked audio. Clippy with -D warnings and all tests pass.

## What is in 0.4.6

- **Clip edit tools.** Select a video or photo clip and use the icon row at the top of the clip inspector: Crop, Rotate 90 left, Rotate 90 right, Flip horizontal, Flip vertical and Reset. Crop turns the preview into a crop editor: the whole frame shows behind a white crop box with a thirds grid and four corner handles. Drag any corner to set the crop, then click the check to apply or the X (or Esc) to cancel. Crop, rotation and flips are stored on the clip and both the preview and the exported MP4 use the same transforms.
- **Canvas / Background for Fit clips.** Open the project details (no clip selected) and find Canvas / Background: Blur, Colour or Black. With Fit clips, the empty bars now get a soft, slightly darkened blurred copy of the clip behind it by default (CapCut look), a plain colour you pick from a row of ten swatches, or plain black. Preview and export follow the choice, and each clip's Fit/Fill setting still works per clip.
- **Project safety.** While there are unsaved changes DogCut writes a recovery copy every 30 seconds. If the app closed or crashed without saving, the home screen shows an "Unsaved project found" card with Reopen and Discard. Save (Ctrl+S) and Save As in the menu keep working; a normal save clears the recovery copy. Undo and Redo (Ctrl+Z / Ctrl+Y) keep the last 50 actions, including clip moves, trims, deletes, crop/rotate/flip and text edits.
- **Small extras.** A Duplicate icon for the selected clip (also Ctrl+D), a "split all at playhead" icon that cuts every clip crossing the playhead on unlocked tracks, and a keyboard shortcut help panel opened from the ? icon at the top right. Shortcuts: Space play/pause, Delete delete clip, Ctrl+Z undo, Ctrl+Y redo, Ctrl+S save, Ctrl+D duplicate, S split, Ctrl+C/Ctrl+V copy/paste, Ctrl+E export, arrows step a frame, Home/End, Esc.
- **Tests.** New unit tests cover crop, rotate and flip in preview pixels and export filters, the blurred/colour/black canvas background in preview and export, plus clippy with -D warnings and the full test suite.

## What is in 0.4.5

- **Timeline polish.** The magnet button turns snapping on and off (on by default). Clips snap to the playhead, to other clip edges and to the start and end of the timeline. Zoom in, Zoom out and the zoom slider keep the playhead in view: if the playhead was on screen it stays in the same place, and if it was off screen the view scrolls to centre it. The fit icon zooms to fit the whole project. The playhead is a thin bright line with a dark edge so it stays visible over light clips while you scroll. All controls are icons only and follow the four themes.
- **Clean clip inspector tabs.** A selected clip shows only the tabs that apply: Video, Speed, Animation, Adjust and Audio (Audio only when the file has sound). There is no AI tab on clips. Every control from earlier versions is still in its tab.
- **Basic animations.** Every video and photo clip has In, Out, Loop and Combo animation tabs. In and Out include Fade, Zoom In, Zoom Out, Slide Left, Slide Right, Slide Up and Slide Down (plus more), each with a duration slider and easing chips. Combo applies an In and an Out preset together. Text blocks have In, Out and Loop tabs with Fade, Pop, Slide and Typewriter (plus more). The preview and the export use the same animation engine, so they match.
- **Fade handles.** Every video and audio clip has two small white circles at the top ends on the timeline. Drag the left circle right for fade in, and the right circle left for fade out; a dark ramp shows the fade area. The value stops at 45 percent of the clip. The same Fade in and Fade out sliders and quick chips are in the clip's Animation tab. Preview, audio mix and export use the same 45 percent cap, so a dragged fade exports exactly as previewed.
- **Tests.** New unit tests check the required animation presets on clips and text, the fade handle value and 45 percent cap, and that timeline zoom keeps the playhead in view. `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass.

## What is in 0.4.4

- **36 text presets, 72 effects.** The text preset grid now has 36 clearly different styles: the 26 from 0.4.0 plus Shadow Pop, Comic Pop, Glass Plate, Gold Plate, White Glow, Black Stroke, Pink Neon, Vaporwave, Teal Box and Script Blue. Every preset has a unique rendered look, checked by a test. The Effects panel already has 72 plain-math effects, well over 20.
- **Faster export on real hardware.** The export panel now uses the GPU encoder when the PC supports it: NVIDIA NVENC first, then Intel QSV, then AMD AMF, with a plain CPU H.264 fallback. DogCut tests each encoder with a tiny probe when the export panel opens, auto-picks the best one, and shows the active encoder in the panel. Hardware encodes keep the same quality target as CRF 16 (constant quality with high-quality tuning). The detected encoder is also written to the export command, so preview and output stay the same.
- **Export speed setting.** Fast, Balanced or Best buttons in the export panel. Fast maps to veryfast (x264) or the fastest hardware preset, Best maps to slow (x264) or the highest-quality hardware preset, Balanced is the default (medium / p5 / medium / balanced). The choice applies to both hardware and CPU encodes, including the effect pre-pass.
- **Per-clip Fit or Fill.** Every video and photo clip has two icon buttons at the top of the clip inspector: Fit keeps the whole picture inside the canvas with black bars, Fill covers the frame and crops from the centre. Fill stays the default for new and existing projects. The preview and the exported MP4 both follow each clip's choice, and a Fit clip is centred with exact black pads so the canvas size never changes.
- **Clip tools: speed, reverse, freeze frame.** The Speed icon opens the speed tab with 0.5x, 1x, 1.5x, 2x and more, and speed changes keep the original voice pitch (the time-stretch path is used automatically). A Reverse icon button plays the clip backwards, picture and its own audio, in preview and export. A Freeze icon button grabs the video frame at the playhead as a PNG, adds it as a 3 second still clip right after the source clip (sliding past any clip in the way), and keeps the source clip's look (Fit, colour, mask, transition) with normal speed and no audio. All buttons are icons only and follow the four themes.
- **Tests.** New unit tests cover the 36 unique presets, speed presets and hardware encoder flags, per-clip Fit/Fill export filters, reverse video and audio filters, and the freeze-frame placement. `cargo clippy --workspace --all-targets -- -D warnings` passes and `cargo test --workspace` passes.

## What is in 0.4.3

- **Canvas aspect ratios.** Pick 16:9, 9:16, 1:1 or 4:5 from the ratio button in the player strip (it shows the current ratio, for example 16:9). The menu lists each preset with its icon, and the active one has a check mark. The preview canvas, the overlay hit areas and the export all use the chosen ratio. A new project starts at 16:9 or takes the shape of the first video or photo you import.
- **Crop-fill in preview and export.** Video and photos now cover the whole canvas and crop the extra from the centre, like CapCut's Fill, instead of showing black bars. The preview and the exported MP4 use the same crop. Export resolution choices follow the ratio: 1080p gives 1920x1080 (16:9), 1080x1920 (9:16), 1080x1080 (1:1) or 1080x1350 (4:5); 720p gives 1280x720, 720x1280, 720x720 or 720x900. The output summary shows the new size.
- **Track hide, lock and mute.** Each video and audio track header has icon buttons: eye for hide, speaker for mute and lock for lock. A hidden track leaves the preview and the export, a muted track leaves the audio mix and the export audio, and a locked track refuses move, trim, split, delete, paste and inspector edits with a "Track is locked" message. The active state is shown with a bright icon on a highlighted button, plus a "Hidden" or "Muted" tag on the lane. The track header is a little wider to fit the icons.
- **Overlay quick menu.** Right-click a text, caption or sticker block on the overlay lane for Edit, Copy, Paste at playhead, Duplicate and Delete. Edit selects the overlay and opens its panel (Text, Captions or Stickers). Duplicate places the copy right after the original. The overlay clipboard stays inside DogCut.
- **Tests.** New unit tests cover the aspect sizes and presets, the overlay copy and the track state flags, next to all earlier tests. `cargo clippy --workspace --all-targets -- -D warnings` passes and `cargo test --workspace` passes.

## What is in 0.4.2

- **Clip quick menu.** Right-click a clip on the timeline for Split at playhead, Copy, Paste at playhead, Duplicate, Mute or Unmute clip audio, and Delete, each with an icon. Duplicate and Paste place the copy right after itself or at the next free spot, so clips never overlap. A muted clip shows a small Muted tag on the timeline.
- **Copy and paste clips.** Ctrl+C copies the selected clip and Ctrl+V pastes it at the playhead on a track of the same kind. The clipboard stays inside DogCut: no system clipboard and no files.
- **Undo and Redo icons in the top bar**, next to Menu, with tooltips. The timeline toolbar keeps its icons too.
- **Export quality choice.** High (CRF 16), Standard (CRF 20) or Small file (CRF 24), with the chosen CRF shown in the output summary. Resolution and frame rate choices stay as before.
- **Home and End keys** jump to the start or the end of the timeline.
- **Theme menu** opens right under the palette button on both the home screen and the editor.
- **Preview fix.** The "Add media to get started" hint no longer shows behind a text or sticker overlay on an empty project.
- **Clean code.** All compiler warnings and all Clippy warnings are fixed in dogcut-app and dogcut-core (`cargo clippy --workspace --all-targets -- -D warnings` passes). Unused icon code is removed. All existing tools and behaviors are unchanged.

## What is in 0.4.1

- **Clearer Light Azure and Light Rose themes.** Both themes were too pale and looked close to White. Now Light Azure is mostly azure with a little white, and Light Rose is mostly pink with a little white. Every surface is tinted: window background, panels, top bar, timeline, tool column, right sidebar, buttons, tiles, dialogs, menus and borders. Text, icons and selected states stay dark and readable on the tint. The theme picker and saving work as before. This release has the same features as 0.4.0.

## What is in 0.4.0

- **Real text preset styles.** The 26 preset tiles are now real CapCut-style looks with real "Aa" previews drawn by the same renderer that paints the preview and the exported MP4. They cover plain white, heavy outline, bold italic, yellow outline, red neon, orange and cyan outlines, neon green, sunset gradient, chrome, fire, retro, rounded white/black/yellow/purple/pink/mint/blue plates, red box, green outline, gold glow, 3D extrude, outline only and script pink. Each has its own fill, outline width, drop shadow, glow, plate corner radius, contrast, letter spacing, weight, italic and typeface look. Windows fonts such as Impact, Arial Bold, Segoe UI Bold and Segoe Script are used when they exist; condensed, wide and script fallbacks are built in. Picking a preset clears stale outline, plate, glow, shadow and effect settings from the last preset.
- **Softer CapCut-like panels.** The Text panel keeps the Text / Animation / Tracking / Text to speech / AI avatar tabs, Basic / Bubble / Effects sub-tabs, font, font size, B / U / I, case, colour, spacing, alignment and the preset grid. Effects, Transitions and Filters tiles use code-drawn sample scenes with different palettes and horizons. Caption style tiles show real rendered "Aa" previews of each template.
- **Icons instead of words.** Timeline Split, Delete, Undo, Redo, add video, add audio and Snap are icon buttons with tooltips. Timeline and preview zoom use - and + icons. Fit is an icon. Rounded corners are larger and borders are softer.
- **Four full app themes.** Pick Black (default, the original dark black/white/gray gradient look), White, Light Azure (light blue) or Light Rose (light pink) from the palette icon in the top bar. The theme styles the whole app: top bar, tool column, panels, preview area, timeline, right sidebar, dialogs, menus, icons and text. The choice is saved between runs.
- **Checks.** Unit tests confirm the 26 presets are distinct, cover plate, outline, glow, shadow, effect and font shape, draw non-empty previews and clear stale settings. The Windows self-test and CI checks from 0.3.3 and earlier still run.

## What is in 0.3.3

- **Stickers panel.** 128 stickers in 11 category chips (Yours, Trending, Shapes, Emoji, Love, Icons, Symbols, Arrows, Frames, Speech, Numbers), all drawn in code as clean vector shapes with plain math: no emoji font and no downloads. Click a tile to add it at the playhead. Stickers are overlay clips and behave like text clips: drag on the preview, scale, rotate, opacity, keyframes, the 24 In / 24 Out / 24 Loop animation presets, and trim in and out on the timeline. Tint colour swatches and a tint amount slider, plus a name search box. The Sticker inspector on the right has Transform, Rotation, Opacity, Tint and Keyframes.
- **Effects panel.** 72 plain-math video effects in 12 categories (Trending, Classic, Light, Camera, 3D, Blur, Mask, Glitch, Distortion, Party, Motion, Edits and more): rose and heart particles, flare, spotlight, glitch stripes, pixelate pulse, RGB split, kaleidoscope, zoom blur, ripple, wave, old film, VHS, shake, snow, rain, bubbles, confetti, light leak, halftone, posterize, edge detect and more. Each effect has an intensity slider and a speed or size slider. The same Rust function runs in the preview and in an export pre-pass, so exported frames match the preview.
- **Transitions panel.** 58 transitions in 13 categories (Favorites, Trending, Classic, Light, Camera, 3D, Blur, Basic, Mask, Slide, Glitch, Distortion, Overlay): fade, white and black flash, wipes in 4 directions, slide, push, zooms, spin, blur, glitch stripes, pixel dissolve, circle, heart and star opens, shape masks, luma wipe, split, mirror and more. Hover a clip join on the timeline to see a small + button, click it, then click a tile. A duration slider sets the length (default 0.5 s). The timeline draws a diamond marker and a band across the cut. The transition is centred on the cut and rendered in the preview and in the exported MP4.
- **Filters panel.** 30 colour looks in 5 categories (Basic, Film, Warm, Cool, Mono) with a strength slider. The filter is applied after the Adjust sliders in preview and in a Rust export pass.
- **Captions panel.** Type text in the box and click Add caption to add it at the playhead. The style picker has font, size, colour swatches, outline on/off and width, background on/off and opacity, position (Top / Middle / Bottom plus a Y slider) and one or two lines. The caption list lets you jump to a caption or delete it, 8 template style tiles apply a full look in one click, and Delete current captions removes them all. Auto captions stay off because Windows offline speech recognition is not reliable enough yet. Captions are drawn by the shared text renderer in the preview and in the exported MP4.
- **Checks.** Windows CI checks that every sticker, effect, transition, filter and caption style changes the real preview and exported frames, transitions render on joins, filters change pixels, captions appear in the exported MP4, the content panels fit at 1366x768 with scrolling and nothing clipped, memory peak is reported, no console window, and all checks from 0.0 to 0.3.2 still pass.

## What is in 0.3.2

- **Video tab with four sub-panels.** Basic has scale, position, rotation, opacity and blend (Normal / Screen / Multiply). Remove BG is a plain-math colour key with a colour picker, an eyedropper that picks the key colour from the preview, tolerance, edge smoothing, shrink edge and spill; a live checkerboard shows behind keyed clips. No AI model is used. Mask has Linear, Mirror, Circle, Rectangle, Heart, Star and Triangle shapes with position X/Y, width, height, feather, rotation and invert; the matte is cached in preview and rendered as a cached alpha matte in export. Retouch shows a short "needs AI" note.
- **Speed tab.** Speed slider and number box from 0.1x to 10x, preset chips (0.25x, 0.5x, 1x, 1.5x, 2x, 4x), speed-curve presets (Montage, Hero, Bullet time, Jump cut, Custom ramp) with a small curve graph drawn in code, and a Pitch toggle. Curves remap video timing and slice audio on the same timeline, so preview and export stay in sync.
- **Audio tab.** Volume slider with number box, Mute, fade in and fade out in seconds, noise reduction on/off with amount, voice boost, bass, treble and reverb. All effects are applied to exported audio and used in preview playback.
- **Adjust tab.** Brightness, contrast, saturation, exposure, highlights, shadows, temperature, tint, sharpen, blur and vignette, each with a slider, a number box and a Reset button. Values are live in preview and baked into export.
- **Checks.** Windows CI checks every new control changes exported pixels or audio, mask and colour key cut pixels, speed changes exported duration and keeps audio in sync, video/speed/audio/adjust panels fit at 1366x768, no console window, PE subsystem 2, and all 0.0 to 0.3.1 checks.

## What is in 0.3.1

- **Text clip Animation tab.** Pinned In | Out | Loop sub-tabs at the top of the panel, with 24 named presets in each drawn in code with plain math. Includes Fade in/out, Zoom in/out, Pop up, Bounce, Slide in from left/right/top/bottom, Wipe left/right/up/down, Typewriter (letters appear one by one) and Erase, Blur in/out, Spin, Flip, Skew, Shake, Pulse, Breathing, Bounce loop, Pulse loop, Shake loop, Wobble loop, Swing loop, Blink loop, Rainbow loop, Float loop, Scroll loop, Spin loop, Flip loop, Heartbeat and more. Each tile shows its own small animated "Aa" preview when hovered and applies on click. Selected preset is highlighted.
- **Video clip Animation tab.** Pinned In | Out | Loop | Mix sub-tabs, 24 presets in each (Fade in/out, Zoom in/out, Pop up, Slide each side, Wipe each side, Blur in/out, Spin, Flip, Shake, Pulse, Flash, Stretch, Tilt, Roll and more). The Mix section shows 17 In + Out combination pairs as tiles (Fade in + out, Zoom in + out, Slide across, Wipe across, Pop up + out, Shake in + out and more).
- **Duration and easing.** Every animation has a duration slider plus number in seconds, and an easing choice (Linear, Ease in, Ease out, Ease in-out). In starts at the clip start, Out ends at the clip end, loops use the loop period. Animations blend with keyframes and with the old Fade to black sliders.
- **One renderer for preview and export.** Text animations are applied inside the shared `art.rs` layer renderer (used by preview and exported PNG frames). Video animations use one math engine in `dogcut-core/src/anim.rs`; the preview applies it in Rust and the exporter mirrors it with FFmpeg expressions.
- All 0.3.0 features stay: project cards, CapCut-style right sidebar, full text panel, Transform and keyframes, offline text to speech, code-drawn avatars, vector icons, no console window, native Rust with no Electron, no web view, no AI models, black/white/gray theme, dog logo, under 100 MB.

## What is in 0.3.0

- **Home screen with project cards.** Every saved project is a card in a grid, newest first, with a real thumbnail (the first frame or the chosen cover frame), name, duration and date. Big **New project** button. The selected card shows **Cover**, which opens a frame picker slider; the chosen frame is saved with the project. Right-click a card for Open, Rename, Duplicate, Export MP4, Set cover, Show in folder and Delete (asks once). Double-click opens the editor in the same window.
- **New right sidebar.** About 330 px wide, fully visible at 1366x768 and 1600x900, with vertical scrolling inside and nothing clipped. Icon tab strip: Text, Animation, Tracking, Text to speech, AI avatar for a text clip; Video, Audio, Speed, Animation, Adjust, AI for a video clip. Tool tabs toggle: click to open, click again to go back.
- **Full text panel.** Live text box and Basic | Bubble | Effects sub-tabs. Basic: Windows font picker with previews, font size slider and number, B / U / I, case AA / aa / Aa, colour palette and custom picker, character and line spacing, horizontal and vertical alignment, and 26 preset style tiles. Bubble: 16 bubble presets drawn in code. Effects: 16 text effects (neon, gradient, fire, glitch, pixel, 3D, drop shadow, outline only, reflection, stamp, film grain, chrome, retro, water, rainbow, sketch). Every tile changes the preview and the exported MP4.
- **Transform and keyframes.** Collapsible Transform with Scale, Uniform scale, Position X/Y, Plane rotation, alignment, Blend, Opacity, Stroke, Background, Glow and Shadow. Keyframe diamonds add and remove keyframes at the playhead; scale, position, rotation and opacity ease smoothly between them in the preview and the export.
- **Offline Text to speech.** Uses the built-in Windows voices (SAPI) to make a WAV and adds it on the audio track at the text start. No internet. Tracking shows a clean not available yet panel. AI avatar adds four plain code-drawn avatar shapes as overlay images (no AI model).
- **More icons, less text.** A vector icon set drawn in code (no emoji) for every tool, tab, action, button and right-click menu item, with tooltips.
- **Preview matches export.** Text, bubbles, effects, stickers and avatars are drawn by one shared renderer in `dogcut-core/src/art.rs`, used by both the preview and the exporter.
- All 0.2.3 features stay: no console window ever, Windows GUI subsystem, hidden child processes, rounded corners, clean logo, snappy preview, empty project, multi-track drag and drop, removal tools, import, preview and export.

## What is in 0.2.3

- **No console window, ever.** DogCut never opens a terminal, console or PowerShell window: not on startup, New project, import, preview, export, error or when it calls ffmpeg/ffprobe. Not even a quick flash.
- **True Windows GUI app.** Release builds use `windows_subsystem = "windows"`, so Windows attaches no console to `DogCut.exe`. The Windows CI build reads the PE header of the release exe and fails if the subsystem is not 2 (Windows GUI).
- **Hidden child processes.** Every `ffmpeg.exe` and `ffprobe.exe` call goes through one helper, `dogcut_core::process::hidden_command`. It starts the program directly with `CREATE_NO_WINDOW` (0x08000000) and captures output through pipes. DogCut never uses a shell, cmd, PowerShell, batch file or VBS launcher. CI scans the source and fails if any other `Command::new` appears or if a script launcher exists.
- **Runtime proof in CI.** The Windows self-test runs the full export (and the removal tool exports) inside a watcher that checks the process has no console and that no visible console window appears, even for a moment. The report line `no console window ...: ok` is required for PASS.
- **No installer, uninstaller or first-run setup.** DogCut is the unzipped folder, so nothing else starts or shows a window.
- All 0.2.2 features stay.

## What is in 0.2.2

- **Rounded corners fixed everywhere.** All buttons, tabs, cards, sliders, panels, popups, timeline clips and thumbnails are drawn through one rounded-shape helper with real rounded corners and a soft anti-aliased edge. No square colour or square image shows past a rounded corner. A headless raster check in CI confirms that corner pixels stay empty and edges are soft.
- **Clean dog logo.** The logo is now a real RGBA cutout: transparent rounded corners, a soft alpha edge and no white fringe. It sits cleanly on any background and at every size (top bar, home screen, new-video screen, window icon).
- **Snappier UI.** Preview frames are composed on a worker thread, so playback start, dragging, clicking, tab switches and scrolling never wait for a JPEG decode, keyer pass or resize. Thumbnails are decoded on worker threads too.
- **New empty project.** Use **Start empty project** on the home screen or the **New video** screen to open the editor with no media and add photos, videos and music later. The import-first flow still works.
- **CapCut-style drag and drop.** Drag photos, videos and music from the left Media/Audio panel onto any track. Reorder clips by dragging, trim with the visible edge handles, drag text and stickers directly on the preview canvas, and drop files from Explorer straight into the app.
- **Multi-track timeline.** An **Overlay** row for text, captions and stickers, a main video track, an overlay video track for images, and audio/music tracks. Text and stickers are real timeline elements: move, trim and delete them.
- All 0.2.1 tools stay: Green, Colour, BG, Watermark, Silence, import, preview and export.

## What is in 0.2.1

### Removal tools (new in 0.2.1)

All removal tools are plain local math in Rust and the linked FFmpeg. No AI, no models, no downloads. Every tool shows its result in the preview and is applied to the exported MP4.

- **Green:** green screen remover with a pure Rust chroma keyer. Pick the key colour from a click on the preview (or use the green preset). Adjust tolerance, edge feather and spill suppression to remove green edges on hair and clothes.
- **Colour:** remove any solid colour from a video clip or photo with the same keyer. Pick the colour from the preview or set R, G and B by hand. Photos (JPG, PNG, BMP, WebP) can be imported and become 5 second clips.
- **BG:** background remover using an edge-colour cutout. It samples the colours of the frame edge pixels, builds a colour range, cuts pixels near that range and adds feather. It works well on plain or simple backgrounds and can fail on busy backgrounds or when the subject touches the frame edge; the panel says this clearly. It is not an AI model.
- **Watermark:** remove a watermark from a fixed area. Draw the box once on the preview, or place it in a corner, and DogCut reuses that box on every frame. Three fill modes: FFmpeg **delogo** (fills from the box border), **blur fill** (blurs nearby pixels over the box) and **clone fill** (copies the neighbouring patch over the box). The box is removed before your text and sticker overlays are added.
- **Silence:** remove silent parts from the selected audio or video clip below a loudness threshold (default -40 dB). Uses 50 ms RMS loudness windows and closes the gap by moving later clips on the same track left. Undo restores the clip.

### Editor and playback

### Home and new video

- The first screen is a clean home menu. It lists your saved projects and has a **New video** button.
- Click a project to open it in the editor.
- **New video** lists videos from your Videos, Desktop and Downloads folders (and videos used by your projects), plus a **New** button, **Start empty project** and **Browse files...**. **Start empty project** also appears on the home screen and opens the editor with no media.
- The editor, home and new-video screens all use the same window. DogCut never opens another app window.

### Editor layout

The editor follows the CapCut layout structure, in black, white and gray tones:

- **Top bar**: Menu, DogCut logo, project name, Export button. The window icon is the DogCut dog logo.
- **Left tool column**: Media, Audio, Text, Stickers, Effects, Green, Colour, BG, Watermark, Silence, Transitions, Captions, Filters. Every tab is a working local tool.
- **Media panel**: import box and media list with thumbnails. Click a file to add it to the timeline, or drag it to a track. Photos go to the overlay video track when dropped on the top Overlay row.
- **Preview player**: player title, timecode, play/pause, frame step and zoom controls. Click the canvas to play or pause.
- **Right inspector**: Details when no clip is selected; Video, Audio, Speed, Animation and Adjust tabs for the selected clip.
- **Bottom timeline**: toolbar row, ruler, playhead, Overlay row for text/captions/stickers, video tracks (main and overlay) and audio tracks with clip thumbnails, zoom slider, snap, undo/redo, add video or audio track, fit.

Paid, cloud and AI items from CapCut are left out: no Pro, Share, AI avatars, AI clipper, EditPilot or assistant. DogCut has no AI features at all.

### Tools and features

- Import by button or drag and drop. Multi-track video and audio timeline.
- Trim a clip by dragging its left or right edge (the selected clip shows edge handles). Split at the playhead with the Split button or `S`.
- Move clips along a track or to another compatible track. Dragging over another clip pushes past it, so clips can be reordered by dragging. Delete clips. Snap to playhead and clip edges.
- Drag a media item from the left panel and drop it on a lane: the Overlay row (images on the overlay track), video tracks or audio tracks. Drop files from Explorer into the window to import them.
- Drag text, captions and stickers on the preview canvas to move them. Their blocks on the Overlay row can be moved, trimmed and deleted.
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
| `Delete` or `Backspace` | Delete selected clip or selected text/sticker |
| `Ctrl+C` | Copy selected clip |
| `Ctrl+V` | Paste clip at playhead |
| `Ctrl+Z` | Undo |
| `Ctrl+Shift+Z` or `Ctrl+Y` | Redo |
| `Ctrl+S` | Save project |
| `Ctrl+O` | Open project |
| `Ctrl+E` | Open Export |
| `Left` / `Right` | Step one frame |
| `Home` / `End` | Jump to start / end |
| `Esc` | Close menu / back from New video |
| `Shift` + mouse wheel | Scroll timeline time |

Timeline: drag clips to move or reorder them. Drag a clip edge to trim it. Drag an overlay block on the Overlay row to move it, or its edge to trim it. Click the ruler and drag to move the playhead. Drag text and stickers on the preview to move them.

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

The Windows release build runs `cargo test --workspace`, a PE-header and source check for hidden child processes, and `DogCut.exe --self-test` in GitHub Actions. It creates a 1080p clip, prepares the preview and audio copies, composites 60 preview frames, checks preview quality, exports 720p and source-quality 1080p MP4s, checks export quality (PSNR, SSIM, bitrate, resolution and frame rate against the source), starts an empty project and adds a photo and music, drops a photo on the overlay track, raster-checks rounded corners and the logo cutout, and times the main UI actions plus one headless repaint frame each. The results go to `report.txt`.

## Build from source

Requirements: Rust stable, Git, and FFmpeg/ffprobe.

```sh
cargo test --workspace
cargo build --release -p dogcut-app
```

The binary is `target/release/DogCut.exe` on Windows and `target/release/DogCut` on Linux.

Put `ffmpeg.exe` and `ffprobe.exe` next to `DogCut.exe`, or set `DOGCUT_FFMPEG_DIR` to the folder that holds FFmpeg.

The GitHub Actions workflow `.github/workflows/windows.yml` downloads FFmpeg, builds the release exe, runs the self-test, makes the zip and publishes the release asset.

## Roadmap

- Phase 1 (done): import, timeline, trim, split, move, delete, snap, preview with audio, volume, undo/redo, save/open, export.
- Phase 2 (done in 0.2.0): project home screen, new-video screen, CapCut-style layout, text, captions, stickers, effects, transitions, filters, speed, fades, adjust, high-quality export, logo.
- Phase 3 (done in 0.2.2): green screen, solid colour remover, background remover, watermark remover, remove silent parts, rounded UI, clean logo, snappy preview worker, empty project, multi-track drag and drop. 0.2.3: no console window anywhere, hidden child processes, CI proof. 0.3.0: project cards with thumbnails and cover frames, CapCut-style right sidebar, full text panel with presets, bubbles and effects, Transform with keyframes, offline text to speech, code-drawn avatars, vector icon set. 0.3.1: text and video animation tabs with In/Out/Loop presets (24 each), Mix In + Out combos, hover-animated tiles, duration and easing, keyframe blending. 0.3.2: video tools (basic transform, remove BG colour key with eyedropper and checkerboard, 7 mask shapes), speed curves and pitch toggle, audio effects, full adjust sliders with number boxes. 0.3.3: content panels built for real: 128 vector stickers with tint and search, 72 math video effects, 58 transitions on clip joins with timeline marker, 30 colour filters and manual captions with 8 style templates. 0.4.0: 26 real text preset styles with live previews (now 36), sample-scene effect/transition/filter tiles, rendered caption tiles, icon toolbars, softer rounded UI and four full app themes (Black, White, Light Azure, Light Rose). 0.4.1: clearer Light Azure and Light Rose themes on every surface. 0.4.2: timeline clip right-click menu (split, copy, paste, duplicate, mute, delete), Ctrl+C/Ctrl+V for clips, Undo/Redo icons in the top bar, export quality choice (CRF 16/20/24), Home/End keys, theme menu position fix, and all compiler and Clippy warnings fixed. 0.4.3: aspect ratio presets (16:9, 9:16, 1:1, 4:5) with crop-fill in preview and export, track hide/lock/mute icon controls, and a right-click menu for text and sticker overlays. 0.4.4: 36 distinct text presets, hardware export encoders (NVENC/QSV/AMF with CPU fallback) and export speed Fast/Balanced/Best, per-clip Fit/Fill icon buttons, per-clip speed with normal pitch, reverse clip and freeze frame buttons. 0.4.5: timeline snap toggle, zoom keeping the playhead in view, fit-to-project icon and a clearer playhead line; clean clip inspector tabs; In/Out/Combo clip animations and text In/Out animations with duration; draggable fade handles on clip ends with matching inspector sliders and exact export.
- Phase 4: a separate Android app that reuses `dogcut-core`.

## Project layout

- `dogcut-core`: project model, media preparation, preview compositor, keyer and watermark tools (`keyer.rs`), silence analysis, audio mixer, export command builder and self-test.
- `dogcut-app`: native desktop window, home and new-video screens, editor panels, timeline, playback, file dialogs and settings.
- `assets/logo.png`: DogCut dog logo (used in the app and as the window icon).
- `assets/Ubuntu-Light.ttf`: font used for text, captions and titles in exports. Ubuntu Font Licence 1.0. It is embedded in the app and used to render text to PNG during export.

## License

DogCut is licensed under GPL-3.0-or-later. The bundled FFmpeg build is GPLv3 and includes libx264. The embedded Ubuntu font is under the Ubuntu Font Licence 1.0. See `LICENSE`.

DogCut has no accounts, no ads, no analytics, no AI and no network code. It only runs the local `ffmpeg` and `ffprobe` programs to read media, make previews and export.
0.4.6: clip crop box, rotate 90 and flip tools with preview and export match; Canvas/Background for Fit bars (blurred copy, colour swatches or black) in project details; 30-second recovery auto-save with reopen offer; Save/Save As and 50-step undo/redo; Duplicate button, split-all-at-playhead icon, Ctrl+D and a shortcut help panel from the ? icon.
0.4.7: clip Keyframe tab (Position X/Y, Scale, Rotation, Opacity and Volume) with a draggable, clickable, right-click-deletable diamond row on the timeline; mask drag and resize on the preview; Remove colour with Similarity and Smoothness; volume keyframes with a curve line on audio clips and one-toggle Ducking to 25 percent under voice.
0.4.8: transitions draggable onto timeline joins with Dissolve, Circle and Rotate added; speed curve graph with 3 to 5 draggable points and Hero, Bullet and Jump presets drawn on clips, pitch kept normal in export; right-click Detach audio and Extract audio; Copy settings and Paste settings; Save as my preset for text with a My presets row.
0.4.9: split screen layouts with seven tiles and thin separators in preview and export; Underline and Sparks stickers (130 total); Equalizer Bass, Mid and Treble plus Normalize loudness button and Noise reduction strength slider; voiceover recording with microphone icon, live level meter and Stop; export frame PNG, audio MP3 and In-to-Out range from the Export window.
0.4.10: audio mixer with Mute, Solo, Volume, live level and Master LUFS; drag-box multi-select, move, delete, copy, ripple delete and saved markers; project settings for resolution, frame rate and background colour; Stabilize and Sharpen clip tools in preview and export.
0.4.11: keyframe easing menu with curve icon in preview and export; preview drag outline with corner and rotate handles; text panel with nine bundled fonts and spacing, stroke, background and align controls; code-made sound effects row with preview play and add at playhead.
0.4.12: media library with Import folder, search, favorite stars, sort by name/date/length and filmstrip video cards; right-click Replace clip keeps place, length, speed, keyframes and effects; Detect beats with blue B markers on the ruler and Snap to beats; batch export of several In/Out ranges as name_01.mp4, name_02.mp4 in one folder; project templates saved from the top bar and shown as cards on the start screen with media asked again.
0.4.13: subtitle panel with SRT import/export and editable list with Go to; preview quality dropdown Full/Half/Quarter with disk frame cache; project version history keeps the last 10 manual saves with Open and confirmed Restore; RGB colour curves in the Adjust tab with All, Red, Green and Blue channels, a point-drag graph and Reset, used in preview and export.
0.4.26: two-column Export dialog with fixed export button; clear 12 px scroll bars; full style names under taller style tiles.
0.4.25: font chip never clips; wider Export dialog; inspector padding + always-visible scroll bar; 4-column text style grid with names under tiles.
0.4.24: full screenshot tour (31 surfaces, fades finished); compact text colour swatch; one All chip in Filters; font row width fix.
0.4.23: text style preset search; empty search message.
0.4.22: filters panel search; effects and filters show a message when a search has no match.
0.4.21: transitions panel search; self-test times every 0.4.15-0.4.20 control and fails above 500 ms.
0.4.20: zoom keys (= and -), Z zooms to the selected clip, Shift+Z fits the project; help panel lists them.
0.4.19: three more canvas ratios (4:3, 3:4, 21:9) in the ratio menu and settings presets; custom size picks the closest of all seven ratios.
0.4.18: Apply to all joins for transitions; effect name search box; right-click menu on empty timeline space (paste, select all, marker, clear In/Out, zoom to fit).
0.4.17: trim start or end to the playhead from the clip menu or Q and W; timeline auto-scrolls while a clip is dragged near an edge.
0.4.16: home project search and sort (Newest, Name A-Z, Longest); thin real waveform strip on tall video clips with sound; Ctrl+A selects all clips on unlocked tracks.
0.4.15: real audio waveforms on the timeline that follow trim, speed and reverse; full screen preview from the button or the F key; GIF export (480 px wide, 15 fps, up to 8 seconds); I and O set In and Out points; Ctrl + mouse wheel zooms the timeline around the pointer.
0.4.14: export presets (YouTube 1080p, YouTube 4K, Shorts / Reels, WhatsApp small, Custom) with bitrate and CRF sliders, real encoder picker (x264, x265, NVENC, QSV, AMF) and estimated file size; missing media relink window with Locate, Locate folder, Skip and Relink all found; draggable track heights with double-click reset; clip colour labels and clip rename; Auto enhance button with one-click undo.
