//! Dedicated Crime Syndicate Scaleform speech-bubble renderer (`v1.0.0-beta.6`).
//!
//! Replaces sharp-edged, throttled, stepped-fade bubbles with our own D3D12-safe 9-slice rounded
//! card (`cs_speech.gfx`, 12 px corner radius):
//! - **Zero jitter**: updated every render frame (`g.every(0)`) with sub-pixel float screen
//!   coordinates and frame-rate-independent exponential smoothing (snaps cleanly on camera cuts).
//! - **Buttery-smooth continuous fade**: continuous cubic ease-in (220 ms) and ease-out (450 ms)
//!   alpha (`0.0..=100.0`) updated every frame — zero stepped jumps!
//! - **Zero phrase truncation**: wraps cleanly across up to 8 lines and expands `(bw, bh)` to fit
//!   the entire text without ever cutting phrases short or appending `…`.
//! - **Auto-hide**: cleanly hides during cutscenes, Photo Mode, Pause Menu, and active Phone UI.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;

use viper::scaleform::{Movie, MovieArg, MovieValue};
use viper::speech::Priority;
use viper::{Game, Ped, ScriptHandle, Vec3};
use viper_rt::math;

static CS_SPEECH_GFX: &[u8] = include_bytes!("cs_speech.gfx");

const MAX_BUBBLES: usize = 8;
const PAD: f32 = 12.0;
const TAIL: f32 = 10.0;
const ABOVE_HEAD_M: f32 = 0.34;
const HEAD_FALLBACK_M: f32 = 0.72;
const MAX_DIST_M: f32 = 34.0;
const BUBBLE_INNER_W: f32 = 348.0;
const LINE_H: f32 = 25.0;
const NAME_H: f32 = 22.0;
const FADE_IN_MS: f32 = 220.0;
const FADE_OUT_MS: f32 = 450.0;
const SNAP_JUMP_PX: f32 = 220.0;

#[derive(Clone, Debug)]
pub(crate) struct BoxLayout {
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) name_h: f32,
    pub(crate) name: String,
    pub(crate) text: String,
    pub(crate) lines: usize,
}

fn sanitize_field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' => ' ',
            _ => c,
        })
        .collect()
}

fn char_px_20(c: char) -> f32 {
    match c {
        ' ' => 6.4,
        'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | '`' => 6.0,
        'f' | 'j' | 'r' | 't' | 'I' | '(' | ')' | '[' | ']' | '-' => 8.2,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' | '–' => 17.6,
        'A'..='Z' | '$' | '&' | '#' => 14.2,
        '0'..='9' => 12.6,
        _ => 11.8,
    }
}

fn str_px_20(s: &str) -> f32 {
    s.chars().map(char_px_20).sum()
}

/// Wraps `text` cleanly into `1..=8` lines with ZERO mid-phrase truncation and computes exact
/// rounded-card dimensions `(w, h, name_h)` matching `SpeechCs.hx`.
pub(crate) fn layout_no_truncate(tag: &str, text: &str, max_inner_w: f32) -> BoxLayout {
    let clean_name = sanitize_field(tag.trim());
    let clean_text = sanitize_field(text.trim());
    let space_w = char_px_20(' ');
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0f32;
    let mut max_line_w = if clean_name.is_empty() {
        0.0
    } else {
        str_px_20(&clean_name) * 0.88
    };

    for word in clean_text.split_whitespace() {
        let ww = str_px_20(word);
        if cur.is_empty() {
            cur.push_str(word);
            cur_w = ww;
        } else if cur_w + space_w + ww <= max_inner_w {
            cur.push(' ');
            cur.push_str(word);
            cur_w += space_w + ww;
        } else {
            if cur_w > max_line_w {
                max_line_w = cur_w;
            }
            lines.push(cur);
            cur = String::from(word);
            cur_w = ww;
        }
    }
    if !cur.is_empty() {
        if cur_w > max_line_w {
            max_line_w = cur_w;
        }
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let line_count = lines.len();
    let joined = lines.join("\r");
    let name_h = if clean_name.is_empty() { 0.0 } else { NAME_H };
    let w = (max_line_w + PAD * 2.0 + 10.0).clamp(110.0, max_inner_w + PAD * 2.0 + 16.0);
    let h = (PAD * 2.0 + name_h + (line_count as f32) * LINE_H + 4.0).max(46.0);
    BoxLayout {
        w,
        h,
        name_h,
        name: clean_name,
        text: joined,
        lines: line_count,
    }
}

/// Continuous smooth cubic ease-in (220 ms) and cubic ease-out (450 ms) alpha curve in `0.0..=1.0`.
pub(crate) fn smooth_time_alpha(now_ms: u64, start_ms: u64, end_ms: u64) -> f32 {
    if end_ms <= start_ms || now_ms <= start_ms || now_ms >= end_ms {
        return 0.0;
    }
    let elapsed = (now_ms - start_ms) as f32;
    let remaining = (end_ms - now_ms) as f32;
    let fade_in = if elapsed < FADE_IN_MS {
        let t = (elapsed / FADE_IN_MS).clamp(0.0, 1.0);
        let inv = 1.0 - t;
        1.0 - inv * inv * inv
    } else {
        1.0
    };
    let fade_out = if remaining < FADE_OUT_MS {
        let t = (remaining / FADE_OUT_MS).clamp(0.0, 1.0);
        let inv = 1.0 - t;
        1.0 - inv * inv * inv
    } else {
        1.0
    };
    fade_in.min(fade_out).clamp(0.0, 1.0)
}

/// Fast `no_std` exponential decay approximation `exp(-x)` for `x >= 0` (exact to <0.5% for
/// frame dt `0..0.1s`, zero external crate needed).
fn fast_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        1.0
    } else {
        1.0 / (1.0 + x + 0.5 * x * x + 0.166_666_7 * x * x * x)
    }
}

/// Frame-rate-independent exponential coordinate smoother (snaps cleanly on first frame or >220px jump).
pub(crate) fn smooth_screen_pos(
    prev: Option<(f32, f32)>,
    target: (f32, f32),
    dt_ms: u64,
) -> (f32, f32) {
    let Some((px, py)) = prev else {
        return target;
    };
    let dx = target.0 - px;
    let dy = target.1 - py;
    if dx * dx + dy * dy >= SNAP_JUMP_PX * SNAP_JUMP_PX || dt_ms == 0 {
        return target;
    }
    let dt_s = (dt_ms.min(100) as f32) / 1000.0;
    // lambda = 26.0 -> ~38 ms time constant: razor-glued to speaker with zero sub-pixel tremor!
    let k = (1.0 - fast_exp_neg(dt_s * 26.0)).clamp(0.12, 1.0);
    (px + dx * k, py + dy * k)
}

/// Smooth continuous distance scale (`0.78..=1.0`, no stepped jumps!).
pub(crate) fn smooth_distance_scale(dist_m: f32) -> f32 {
    let t = ((dist_m - 6.0) / 22.0).clamp(0.0, 1.0);
    1.0 - 0.22 * t
}

struct ActiveBubble {
    ped: ScriptHandle,
    color: u32,
    boxed: BoxLayout,
    start_ms: u64,
    end_ms: u64,
    smooth_pos: Option<(f32, f32)>,
    smooth_scale: Option<f32>,
    vis_alpha: f32,
    is_ambient: bool,
}

#[derive(Default)]
struct CsSpeechState {
    movie: Option<Movie>,
    shown: bool,
    failed: bool,
    last_spec: String,
    last_ms: u64,
    bubbles: Vec<ActiveBubble>,
    choice: Option<ActiveChoice>,
    last_choice_spec: String,
}

struct RenderItem {
    x: f32,
    y: f32,
    scale: f32,
    alpha: f32,
    color: u32,
    boxed: BoxLayout,
    dist: f32,
}

impl RenderItem {
    fn rect(&self) -> (f32, f32, f32, f32) {
        let s = self.scale / 100.0;
        let w = self.boxed.w * s;
        let h = (self.boxed.h + TAIL) * s;
        (self.x - w * 0.5, self.y - h, self.x + w * 0.5, self.y)
    }
}

/// Pushes overlapping simultaneous bubbles apart vertically so multi-speaker briefings never collide.
pub(crate) fn unstack_rects(items: &mut [(f32, f32, f32, f32)]) {
    // Each tuple is (x, y, w, h) where (x, y) is bottom-center of bubble+tail.
    for i in 1..items.len() {
        for _ in 0..8 {
            let (ax, ay, aw, ah) = items[i];
            let (ax0, ay0, ax1, ay1) = (ax - aw * 0.5, ay - ah, ax + aw * 0.5, ay);
            let hit = items[..i].iter().find_map(|&(bx, by, bw, bh)| {
                let (bx0, by0, bx1, by1) = (bx - bw * 0.5, by - bh, bx + bw * 0.5, by);
                if ax0 < bx1 && bx0 < ax1 && ay0 < by1 && by0 < ay1 {
                    Some(by0)
                } else {
                    None
                }
            });
            match hit {
                Some(by0) => items[i].1 -= (ay1 - by0) + 6.0,
                None => break,
            }
        }
    }
}

fn unstack_items(items: &mut [RenderItem]) {
    let mut rects: Vec<(f32, f32, f32, f32)> = items
        .iter()
        .map(|it| {
            let s = it.scale / 100.0;
            (it.x, it.y, it.boxed.w * s, (it.boxed.h + TAIL) * s)
        })
        .collect();
    unstack_rects(&mut rects);
    for (it, &(_, y, _, _)) in items.iter_mut().zip(rects.iter()) {
        it.y = y;
    }
}

fn project_world(
    view: &viper::camera::CameraView,
    ui_w: f32,
    ui_h: f32,
    p: Vec3,
) -> Option<(f32, f32, f32)> {
    let [right, fwd, up] = math::basis_of(view.rotation);
    let fov = if view.fov.is_finite() && view.fov > 1.0 && view.fov < 170.0 {
        view.fov
    } else {
        50.0
    };
    let f = math::forward((fov * 0.5).to_radians());
    let tan_v = if f.y.abs() > 1e-4 { (f.x / f.y).abs() } else { 0.4663 };
    let tan_h = tan_v * ui_w / ui_h;
    let d = p - view.position;
    let depth = d.dot(fwd);
    if depth <= 0.35 {
        return None;
    }
    let nx = d.dot(right) / (depth * tan_h);
    let ny = d.dot(up) / (depth * tan_v);
    if !nx.is_finite() || !ny.is_finite() || nx.abs() > 1.05 || ny.abs() > 1.1 {
        return None;
    }
    Some(((0.5 + 0.5 * nx) * ui_w, (0.5 - 0.5 * ny) * ui_h, depth))
}

fn encode_frame(items: &[RenderItem]) -> String {
    let mut s = String::new();
    for it in items {
        if !s.is_empty() {
            s.push('\n');
        }
        let _ = write!(
            s,
            "b\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
            it.x,
            it.y,
            it.scale.clamp(25.0, 400.0),
            (it.alpha * 100.0).clamp(0.0, 100.0),
            it.color,
            it.boxed.w as u32,
            it.boxed.h as u32,
            it.boxed.name_h as u32,
            it.boxed.name,
            it.boxed.text
        );
    }
    s
}

struct SyncCell(RefCell<CsSpeechState>);
// SAFETY: Crime Syndicate mod hooks run exclusively on GTA VI's main script thread.
unsafe impl Sync for SyncCell {}

static SPEECH_UI: SyncCell = SyncCell(RefCell::new(CsSpeechState {
    movie: None,
    shown: false,
    failed: false,
    last_spec: String::new(),
    last_ms: 0,
    bubbles: Vec::new(),
    choice: None,
    last_choice_spec: String::new(),
}));


// Vice-City D-Pad / [N]/[Y] Choice HUD state (driven every frame alongside NPC speech bubbles).
const CHOICE_FADE_IN_MS: f32 = 220.0;
const CHOICE_FADE_OUT_MS: f32 = 450.0;
const CHOICE_SHINE_MS: u64 = 1_000;

struct ActiveChoice {
    is_pad: bool,
    left_label: String,
    right_label: String,
    countdown: String,
    alpha: f32,
    visible: bool,
    picked_side: u8,
    picked_ms: u64,
}

fn send_choice_spec(st: &mut CsSpeechState, g: &Game<'_>, spec: String) {
    if spec == st.last_choice_spec {
        return;
    }
    let Some(m) = &st.movie else {
        st.last_choice_spec = spec;
        return;
    };
    let _ = m.call(g, "root.choice_frame", &[MovieArg::Str(&spec)]);
    st.last_choice_spec = spec;
}

/// Shows or updates the sleek Vice-City Vector D-Pad / [N]/[Y] Choice HUD.
pub(crate) fn choice_show(is_pad: bool, left_label: &str, right_label: &str, countdown: &str) {
    let mut st = SPEECH_UI.0.borrow_mut();
    let l = sanitize_field(left_label.trim());
    let r = sanitize_field(right_label.trim());
    let cd = sanitize_field(countdown.trim());
    match &mut st.choice {
        Some(c) => {
            c.is_pad = is_pad;
            c.left_label = l;
            c.right_label = r;
            c.countdown = cd;
            if c.picked_side == 0 {
                c.visible = true;
            }
        }
        None => {
            st.choice = Some(ActiveChoice {
                is_pad,
                left_label: l,
                right_label: r,
                countdown: cd,
                alpha: 0.0,
                visible: true,
                picked_side: 0,
                picked_ms: 0,
            });
        }
    }
}

/// Triggers the 1-second Vice-City neon shine tween on `side` (`1` = left/No, `2` = right/Yes).
pub(crate) fn choice_pick(g: &Game<'_>, side: u8) {
    let mut st = SPEECH_UI.0.borrow_mut();
    let now = g.now_ms();
    if let Some(c) = &mut st.choice {
        c.picked_side = side;
        c.picked_ms = now;
        c.visible = false;
    }
    if let Some(m) = &st.movie {
        let _ = m.call(g, "root.choice_pick", &[MovieArg::Int(side as i32)]);
    }
}

/// Smoothly fades out the Choice HUD (waits for the 1-second shine tween if a side was picked).
pub(crate) fn choice_hide() {
    let mut st = SPEECH_UI.0.borrow_mut();
    if let Some(c) = &mut st.choice {
        c.visible = false;
    }
}

fn ensure_movie(st: &mut CsSpeechState, g: &Game<'_>) -> bool {
    if st.failed {
        return false;
    }
    if st.movie.is_none() {
        match g.load_movie(CS_SPEECH_GFX) {
            Ok(m) => st.movie = Some(m),
            Err(e) => {
                viper::log!("crime-syndicate: cs_speech.gfx load failed ({e}), using viper::speech fallback");
                st.failed = true;
                return false;
            }
        }
    }
    let Some(m) = &mut st.movie else { return false };
    if !m.ready(g) {
        return false;
    }
    if !st.shown {
        let _ = m.call(g, "root.speech_frame", &[MovieArg::Str("")]);
        if let Err(e) = m.show(g) {
            viper::log!("crime-syndicate: cs_speech.gfx show failed ({e})");
            st.failed = true;
            return false;
        }
        st.shown = true;
    }
    true
}

fn send_spec(st: &mut CsSpeechState, g: &Game<'_>, spec: String) {
    if spec == st.last_spec {
        return;
    }
    let Some(m) = &st.movie else {
        st.last_spec = spec;
        return;
    };
    if let Ok(MovieValue::Int(n)) = m.call(g, "root.speech_frame", &[MovieArg::Str(&spec)]) {
        if n >= 0 {
            st.last_spec = spec;
        }
    }
}

/// Pushes a smooth rounded speech bubble onto `ped` (replacing any prior active bubble for that
/// ped so there is NEVER more than one bubble per speaker!). Returns `false` if the custom movie
/// failed to load so callers can fall back to `viper::speech`.
pub(crate) fn push_bubble(
    g: &Game<'_>,
    ped: &Ped<'_>,
    name: &str,
    icon: char,
    color: u32,
    text: &str,
    duration_ms: u64,
    prio: Priority,
) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut st = SPEECH_UI.0.borrow_mut();
    if st.failed {
        return false;
    }
    let now = g.now_ms();
    let tag = if name.is_empty() {
        String::new()
    } else {
        format!("{icon} {name}")
    };
    let boxed = layout_no_truncate(&tag, text, BUBBLE_INNER_W);
    st.bubbles.retain(|b| b.ped != h);
    st.bubbles.push(ActiveBubble {
        ped: h,
        color,
        boxed,
        start_ms: now,
        end_ms: now.saturating_add(duration_ms.max(2_400)),
        smooth_pos: None,
        smooth_scale: None,
        vis_alpha: 0.0,
        is_ambient: prio == Priority::Ambient,
    });
    true
}

/// Clears any active custom speech bubble on `ped`.
pub(crate) fn clear_ped(ped: &Ped<'_>) {
    let Ok(h) = ped.handle() else { return };
    SPEECH_UI.0.borrow_mut().bubbles.retain(|b| b.ped != h);
}

/// Clears all active custom speech bubbles immediately (e.g. on reset or cutscene).
pub(crate) fn clear_all(g: &Game<'_>) {
    let mut st = SPEECH_UI.0.borrow_mut();
    st.bubbles.clear();
    send_spec(&mut st, g, String::new());
}

/// Per-frame (`g.every(0)`) smooth update & render step!
pub(crate) fn step(g: &Game<'_>, phone_open: bool, wanted: u32) {
    let mut st = SPEECH_UI.0.borrow_mut();
    let now = g.now_ms();
    let dt_ms = if st.last_ms == 0 { 16 } else { now.saturating_sub(st.last_ms).min(100) };
    st.last_ms = now;

    st.bubbles.retain(|b| now < b.end_ms);
    if st.bubbles.is_empty() && st.choice.is_none() {
        if st.shown && !st.last_spec.is_empty() {
            send_spec(&mut st, g, String::new());
        }
        if st.shown && !st.last_choice_spec.is_empty() {
            send_choice_spec(&mut st, g, String::new());
        }
        return;
    }
    if !ensure_movie(&mut st, g) {
        return;
    }

    let me_ok = g.player().ok();
    let owns_pad = me_ok
        .as_ref()
        .is_some_and(|me| crate::empire::is_gameplay_pad_allowed(g, me, now));
    let hidden = g.cutscene_active() || phone_open || !owns_pad;
    if hidden {
        send_spec(&mut st, g, String::new());
        send_choice_spec(&mut st, g, String::new());
        return;
    }

    let view = g.rendered_camera();
    // SAFETY: called on GTA VI's main script thread inside `g.every(0)`.
    let (ui_w, ui_h) = unsafe { viper_rt::ui::ui_size() }
        .filter(|&(w, h)| w.is_finite() && h.is_finite() && w >= 320.0 && h >= 240.0)
        .unwrap_or((1920.0, 1080.0));
    let ui_scale = (ui_h / 1080.0).clamp(0.5, 3.0);

    let mut items: Vec<RenderItem> = Vec::with_capacity(st.bubbles.len());
    for b in &mut st.bubbles {
        if b.is_ambient && wanted > 0 {
            continue;
        }
        let Some(ped) = g.ped_from_handle(b.ped) else { continue };
        let head = ped
            .head_position()
            .or_else(|_| ped.position().map(|p| p + Vec3::new(0.0, 0.0, HEAD_FALLBACK_M)));
        let Ok(head) = head else { continue };
        let dist = head.distance(view.position);
        let anchor = head + Vec3::new(0.0, 0.0, ABOVE_HEAD_M);
        let proj = project_world(&view, ui_w, ui_h, anchor);
        let target_vis = if proj.is_some() && dist <= MAX_DIST_M {
            let edge = MAX_DIST_M * 0.82;
            if dist <= edge {
                1.0
            } else {
                ((MAX_DIST_M - dist) / (MAX_DIST_M - edge)).clamp(0.0, 1.0)
            }
        } else {
            0.0
        };
        let step_a = (dt_ms as f32) / 180.0;
        b.vis_alpha = if b.vis_alpha < target_vis {
            (b.vis_alpha + step_a).min(target_vis)
        } else {
            (b.vis_alpha - step_a).max(target_vis)
        };
        let alpha = b.vis_alpha * smooth_time_alpha(now, b.start_ms, b.end_ms);
        let Some((tx, ty, _)) = proj else {
            b.smooth_pos = None;
            continue;
        };
        if alpha < 0.008 {
            continue;
        }
        let (sx, sy) = smooth_screen_pos(b.smooth_pos, (tx, ty), dt_ms);
        b.smooth_pos = Some((sx, sy));

        let target_sc = 100.0 * ui_scale * smooth_distance_scale(dist);
        let sc = match b.smooth_scale {
            Some(prev) => {
                let k = (1.0 - fast_exp_neg((dt_ms as f32 / 1000.0) * 14.0)).clamp(0.1, 1.0);
                prev + (target_sc - prev) * k
            }
            None => target_sc,
        };
        b.smooth_scale = Some(sc);

        items.push(RenderItem {
            x: sx,
            y: sy,
            scale: sc,
            alpha,
            color: b.color,
            boxed: b.boxed.clone(),
            dist,
        });
    }

    items.sort_by(|a, b| a.dist.total_cmp(&b.dist));
    items.truncate(MAX_BUBBLES);
    unstack_items(&mut items);
    let spec = encode_frame(&items);
    send_spec(&mut st, g, spec);

    let mut clear_choice = false;
    let mut choice_spec = String::new();
    if let Some(c) = &mut st.choice {
        let shining = c.picked_side != 0 && now.saturating_sub(c.picked_ms) < CHOICE_SHINE_MS;
        let target_a = if c.visible || shining { 1.0 } else { 0.0 };
        let rate = if target_a > c.alpha { CHOICE_FADE_IN_MS } else { CHOICE_FADE_OUT_MS };
        let step_c = (dt_ms as f32) / rate;
        c.alpha = if c.alpha < target_a {
            (c.alpha + step_c).min(target_a)
        } else {
            (c.alpha - step_c).max(target_a)
        };
        let shine_pct = if shining {
            let elapsed = now.saturating_sub(c.picked_ms) as f32;
            let t = (elapsed / CHOICE_SHINE_MS as f32).clamp(0.0, 1.0);
            // Triangle pulse peaks brightly twice during the 1s hold, zero std::f32::sin needed.
            let p = 1.0 - (t * 2.0 - 1.0).abs() * 0.45;
            (p * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        if c.alpha <= 0.005 && !c.visible && !shining {
            clear_choice = true;
        } else {
            let mode = if c.is_pad { "pad" } else { "key" };
            let cx = ui_w * 0.5;
            let cy = ui_h * 0.87;
            let _ = write!(
                choice_spec,
                "{mode}\t{cx:.1}\t{cy:.1}\t{:.1}\t{:.1}\t{}\t{shine_pct:.1}\t{}\t{}\t{}",
                (100.0 * ui_scale).clamp(25.0, 400.0),
                (c.alpha * 100.0).clamp(0.0, 100.0),
                c.picked_side,
                c.left_label,
                c.right_label,
                c.countdown
            );
        }
    }
    if clear_choice {
        st.choice = None;
        send_choice_spec(&mut st, g, String::new());
    } else if !choice_spec.is_empty() {
        send_choice_spec(&mut st, g, choice_spec);
    }
}

/// Releases the embedded Scaleform movie cleanly on mod hot-reload / shutdown.
pub(crate) fn shutdown(g: &Game<'_>) {
    let mut st = SPEECH_UI.0.borrow_mut();
    st.bubbles.clear();
    send_spec(&mut st, g, String::new());
    if let Some(m) = st.movie.take() {
        m.release(g);
    }
    st.shown = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_beta6_speech_ui_no_truncation_smooth_fade_and_smoothing() {
        // Long phrase must NEVER truncate or contain ellipsis!
        let long = "Stay sharp everybody, nobody from this family rots in Leonida State — we're hitting the yard hard and bringing our people home tonight!";
        let lay = layout_no_truncate("● Strike-1", long, BUBBLE_INNER_W);
        assert!(!lay.text.contains('…'));
        assert_eq!(lay.text.replace('\r', " "), long);
        assert!(lay.lines >= 3 && lay.h >= 110.0);

        // Smooth continuous cubic alpha fade-in (220ms) and fade-out (450ms) — strictly monotonic!
        let a0 = smooth_time_alpha(1000, 1000, 5000);
        let a1 = smooth_time_alpha(1055, 1000, 5000);
        let a2 = smooth_time_alpha(1110, 1000, 5000);
        let a3 = smooth_time_alpha(1220, 1000, 5000);
        assert_eq!(a0, 0.0);
        assert!(a1 > a0 && a2 > a1 && a3 > a2 && (a3 - 1.0).abs() < 1e-4);
        let f1 = smooth_time_alpha(4700, 1000, 5000);
        let f2 = smooth_time_alpha(4900, 1000, 5000);
        assert!(f1 < 1.0 && f2 < f1 && f2 > 0.0);

        // Smooth screen-space EMA damps jitter but snaps on >220px camera cuts!
        let p = smooth_screen_pos(Some((500.0, 400.0)), (510.0, 400.0), 16);
        assert!(p.0 > 500.0 && p.0 < 510.0);
        let snap = smooth_screen_pos(Some((100.0, 100.0)), (600.0, 400.0), 16);
        assert_eq!(snap, (600.0, 400.0));

        // Embedded cs_speech.gfx has valid GFX header!
        assert!(CS_SPEECH_GFX.len() > 10_000 && &CS_SPEECH_GFX[..3] == b"GFX");
    }
}
