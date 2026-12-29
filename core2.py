p='dogcut-core/src/preview.rs'; s=open(p).read()
s=s.replace('''        let mut canvas = RgbaImage::from_pixel(width, height, image::Rgba([8, 9, 10, 255]));''','''        let base_px = if project.bg_mode == 1 {
            image::Rgba([project.bg_color[0], project.bg_color[1], project.bg_color[2], 255])
        } else {
            image::Rgba([8, 9, 10, 255])
        };
        let mut canvas = RgbaImage::from_pixel(width, height, base_px);''',1)
s=s.replace('''            if clip.effect_id != 0 && clip.effect_intensity > 0.001 {
                crate::effects::apply_effect(&mut frame, clip.effect_id, local as f32, clip.effect_intensity, clip.effect_speed);
            }''','''            if clip.effect_id != 0 && clip.effect_intensity > 0.001 {
                crate::effects::apply_effect(&mut frame, clip.effect_id, local as f32, clip.effect_intensity, clip.effect_speed);
            }
            // 0.4.10 stabilize (plain crop smoothing) and sharpen.
            crate::tools::apply_stabilize_rgba(&mut frame, clip.stabilize);''',1)
open(p,'w').write(s)

p='dogcut-core/src/export.rs'; s=open(p).read()
# render_fx_clip stabilize after adjust
s=s.replace('''        crate::tools::apply_adjust_rgba(&mut buf, dw, dh, clip);
        if clip.filter_id != 0 && clip.filter_strength > 0.001 {''','''        crate::tools::apply_adjust_rgba(&mut buf, dw, dh, clip);
        if clip.stabilize > 0.01 {
            if let Some(mut img) = image::RgbaImage::from_raw(dw, dh, buf.clone()) {
                crate::tools::apply_stabilize_rgba(&mut img, clip.stabilize);
                buf = img.into_raw();
            }
        }
        if clip.filter_id != 0 && clip.filter_strength > 0.001 {''',1)
# audio solo in video loop
s=s.replace('''    // Video clips, ordered by track (bottom first), then start time.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden) {
        let audio_on = !track.muted;''','''    // 0.4.10 mixer: any solo track silences the other tracks. Master and
    // track volumes are applied to every clip's audio below.
    let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
    let master_vol = project.master_volume.clamp(0.0, 2.0);
    // Video clips, ordered by track (bottom first), then start time.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden) {
        let audio_on = !track.muted && (!any_solo || track.solo);''',1)
s=s.replace('''    // Audio-only clips.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Audio && !t.muted && !t.hidden) {''','''    // Audio-only clips.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Audio && !t.muted && !t.hidden && (!any_solo || t.solo)) {''',1)
# voice spans loop filter track audible
s=s.replace('''    let mut voice_spans: Vec<(u64, f64, f64)> = Vec::new();
    for track in project.tracks.iter().filter(|t| !t.hidden && !t.muted) {''','''    let mut voice_spans: Vec<(u64, f64, f64)> = Vec::new();
    for track in project.tracks.iter().filter(|t| !t.hidden && !t.muted && (!any_solo || t.solo)) {''',1)
# audio mix loop: add track gain helper and filter
old='''    for c in clips.iter().filter(|c| c.asset.has_audio && !c.clip.muted && (!c.clip.keyframes.is_empty() || c.clip.volume > 0.0001)) {
        let clip = c.clip;
        let src_len = clip.source_span().max(0.02);
        let aidx = c.audio_input.unwrap_or(c.video_input);
        let curve_on = clip.speed_curve != 0;
        let mut post: Vec<String> = Vec::new();
        post.extend(crate::tools::audio_fx_filters(clip));
        if !clip.keyframes.is_empty() || clip.duck {
            let mut e = kf_expr(clip, "t", |k| k.volume.clamp(0.0, 2.0))
                .unwrap_or_else(|| format!("{:.4}", clip.volume.clamp(0.0, 2.0)));'''
new='''    let clip_gain = |cid: u64| -> f32 {
        let tv = project
            .tracks
            .iter()
            .find(|t| t.clips.iter().any(|c| c.id == cid))
            .map(|t| t.volume.clamp(0.0, 2.0))
            .unwrap_or(1.0);
        tv * master_vol
    };
    let clip_audible = |cid: u64| -> bool {
        project
            .tracks
            .iter()
            .find(|t| t.clips.iter().any(|c| c.id == cid))
            .map(|t| !t.hidden && !t.muted && (!any_solo || t.solo))
            .unwrap_or(true)
    };
    for c in clips.iter().filter(|c| {
        c.asset.has_audio
            && !c.clip.muted
            && clip_audible(c.clip.id)
            && (!c.clip.keyframes.is_empty() || c.clip.volume > 0.0001)
    }) {
        let clip = c.clip;
        let src_len = clip.source_span().max(0.02);
        let aidx = c.audio_input.unwrap_or(c.video_input);
        let curve_on = clip.speed_curve != 0;
        let gain = clip_gain(clip.id);
        let mut post: Vec<String> = Vec::new();
        post.extend(crate::tools::audio_fx_filters(clip));
        if !clip.keyframes.is_empty() || clip.duck {
            let mut e = kf_expr(clip, "t", |k| k.volume.clamp(0.0, 2.0))
                .unwrap_or_else(|| format!("{:.4}", clip.volume.clamp(0.0, 2.0)));
            if (gain - 1.0).abs() > 1e-4 {
                e = format!("({e})*{gain:.4}");
            }'''
assert old in s; s=s.replace(old,new,1)
s=s.replace('''        } else {
            post.push(format!("volume={:.4}", clip.volume.clamp(0.0, 2.0)));
        }''','''        } else {
            post.push(format!("volume={:.4}", (clip.volume.clamp(0.0, 2.0) * gain).clamp(0.0, 4.0)));
        }''',1)
# chain video tools in main chain after adjust_filters
s=s.replace('''            chain.extend(crate::tools::adjust_filters(clip));''','''            chain.extend(crate::tools::adjust_filters(clip));
            if !clip.has_panel_fx() {
                chain.extend(crate::tools::video_tool_filters(clip));
            }''',1)
open(p,'w').write(s)

p='dogcut-core/src/audio.rs'; s=open(p).read()
old='''        for track in &project.tracks {
            if track.hidden || track.muted {
                continue;
            }
            for clip in &track.clips {
                if clip.muted || clip.volume <= 0.0001 {
                    continue;
                }
                if let Some(asset) = project.asset(clip.asset_id) {'''
new='''        let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
        let master = project.master_volume.clamp(0.0, 2.0);
        for track in &project.tracks {
            if track.hidden || track.muted || (any_solo && !track.solo) {
                continue;
            }
            for clip in &track.clips {
                if clip.muted || clip.volume <= 0.0001 {
                    continue;
                }
                if let Some(asset) = project.asset(clip.asset_id) {'''
assert old in s; s=s.replace(old,new,1)
old='''        for track in &project.tracks {
            if track.kind != TrackKind::Audio && track.kind != TrackKind::Video {
                continue;
            }
            if track.hidden || track.muted {
                continue;
            }
            for clip in &track.clips {'''
new='''        for track in &project.tracks {
            if track.kind != TrackKind::Audio && track.kind != TrackKind::Video {
                continue;
            }
            if track.hidden || track.muted || (any_solo && !track.solo) {
                continue;
            }
            let gain = track.volume.clamp(0.0, 2.0) * master;
            for clip in &track.clips {'''
assert old in s; s=s.replace(old,new,1)
s=s.replace('''                        volume: clip.volume.clamp(0.0, 2.0),
                        speed,''','''                        volume: (clip.volume * gain).clamp(0.0, 4.0),
                        speed,''',1)
s=s.replace('''                                .map(|k| (k.time, k.volume.clamp(0.0, 2.0)))
                                .collect();''','''                                .map(|k| (k.time, (k.volume * gain).clamp(0.0, 4.0)))
                                .collect();''',1)
# helper functions for mixer levels and LUFS
s+='''
/// 0.4.10 mixer: live level (0..1) of one track at `time`, after its volume.
pub fn track_level(project: &Project, bank: &AudioBank, ti: usize, time: f64) -> f32 {
    let Some(track) = project.tracks.get(ti) else { return 0.0 };
    if track.hidden || track.muted {
        return 0.0;
    }
    let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
    if any_solo && !track.solo {
        return 0.0;
    }
    let mut peak = 0.0f32;
    for clip in &track.clips {
        if time < clip.start || time >= clip.end() || clip.muted {
            continue;
        }
        let Some(wav) = bank.get(&clip.asset_id) else { continue };
        let sf = ((clip.in_point + (time - clip.start) * clip.speed as f64) * wav.sample_rate as f64) as i64;
        let v = wav.sample(sf, 0).abs().max(wav.sample(sf, 1).abs());
        peak = peak.max(v * clip.volume * track.volume);
    }
    (peak * project.master_volume.clamp(0.0, 2.0)).clamp(0.0, 1.0)
}

/// 0.4.10 mixer: approximate loudness in LUFS around `time` using a short
/// plain RMS window of the full mix (with track, solo, mute and master gains).
pub fn master_lufs(project: &Project, bank: &AudioBank, time: f64) -> f32 {
    let mut mix = TimelineAudio::from_project(project, bank);
    let start = (time.max(0.0) - 0.05).max(0.0);
    mix.seek(start);
    let frames = (MIX_RATE as usize / 10).max(480);
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for _ in 0..frames {
        let (l, r) = mix.next_stereo();
        let m = (l as f64 + r as f64) * 0.5;
        sum += m * m;
        n += 1;
    }
    if n == 0 {
        return -60.0;
    }
    let ms = (sum / n as f64).max(1e-10);
    let lufs = -0.691 + 10.0 * ms.log10();
    (lufs as f32).clamp(-60.0, 0.0)
}
'''
open(p,'w').write(s)
EOF
