//! Windows 11-style full-width taskbar and its tray overflow popup.
use super::bar::{battery_glyph, degrees, detail, level_color, load_color, load_track, music_color, net_glyph, on_bar, percent, sky_glyph, spaced, speed, volume_glyph};
use super::quick::{tray_available, tray_label};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::color::Color;
use smooth_core::config::{Detail, DiskShows, Edge, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::i18n::{plural, short_date, span, tr};
use smooth_core::{rect, Rect};

/// Prefix for `Spot.drag` entries belonging to reorderable right-zone taskbar modules.
pub const MOD_PREFIX: &str = "mod:";

pub fn mod_key(i: Island) -> String {
    format!("{MOD_PREFIX}{i:?}")
}

pub fn parse_mod(k: &str) -> Option<Island> {
    match k.strip_prefix(MOD_PREFIX)? {
        "Memory" => Some(Island::Memory),
        "Cpu" => Some(Island::Cpu),
        "Disk" => Some(Island::Disk),
        "Network" => Some(Island::Network),
        "Ai" => Some(Island::Ai),
        "Github" => Some(Island::Github),
        "ScreenTime" => Some(Island::ScreenTime),
        "Wallpaper" => Some(Island::Wallpaper),
        "Pill" => Some(Island::Pill),
        _ => None,
    }
}

/// Standard Windows 11 taskbar height in DIPs.
pub const H: f32 = 48.0;
const BTN_H: f32 = 40.0;
const BTN_Y: f32 = (H - BTN_H) / 2.0;
const BTN_R: f32 = 6.0;
const PAD_X: f32 = 8.0;
const START_W: f32 = 42.0;
pub const SLOT: f32 = 42.0;
const TRAY_SLOT: f32 = 30.0;
const CHEVRON_W: f32 = 28.0;
const DESKTOP_W: f32 = 10.0;
const START_KEY: &str = "start:";

/// Overflow popup grid (Windows 11 uses a compact 5-column grid).
const OVERFLOW_COLS: usize = 5;
const OVERFLOW_CELL: f32 = 40.0;
const OVERFLOW_PAD: f32 = 8.0;

/// Split currently available tray icons into `(on_bar, in_overflow)`.
/// Pinned icons stay on the bar in their configured order; anything beyond `max_bar` spills into overflow.
pub fn split_tray(st: &State, max_w: f32) -> (Vec<usize>, Vec<usize>) {
    let avail = tray_available(st);
    let mut on_bar = Vec::new();
    for key in st.active_tray_pins() {
        if let Some(&i) = avail.iter().find(|&&i| st.tray[i].pin_key == *key) {
            on_bar.push(i);
        }
    }
    let slots = (max_w / TRAY_SLOT).floor() as usize;
    let spilled = if on_bar.len() > slots { on_bar.split_off(slots) } else { Vec::new() };
    let mut overflow: Vec<usize> = avail.into_iter().filter(|i| !on_bar.contains(i) && !spilled.contains(i)).collect();
    overflow.splice(0..0, spilled);
    (on_bar, overflow)
}

pub fn max_tray_width(w: f32) -> f32 {
    (w * 0.22).max(TRAY_SLOT * 2.0)
}

pub fn overflow_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (_, overflow) = split_tray(st, max_tray_width(ctx.w));
    if overflow.is_empty() {
        return (180.0, 56.0);
    }
    let cols = overflow.len().min(OVERFLOW_COLS);
    let rows = overflow.len().div_ceil(OVERFLOW_COLS);
    (OVERFLOW_PAD * 2.0 + cols as f32 * OVERFLOW_CELL, OVERFLOW_PAD * 2.0 + rows as f32 * OVERFLOW_CELL)
}

/// Windows 11-style tray icon button with configurable hover corner radius.
fn tray_btn(ui: &mut Ui, i: usize, q: Rect, glow: f32) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, glow, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}

pub fn overflow_draw(ui: &mut Ui) {
    let (_, overflow) = split_tray(ui.st, max_tray_width(ui.ctx.w));
    let mut a = ui.p.area().inset(OVERFLOW_PAD, OVERFLOW_PAD);
    if overflow.is_empty() {
        ui.center(tr("No tray icons"), a, 12.5, 400, ui.c.dim);
        return;
    }
    for row in overflow.chunks(OVERFLOW_COLS) {
        let mut r = a.cut_top(OVERFLOW_CELL);
        for &i in row {
            let cell = r.cut_left(OVERFLOW_CELL);
            tray_btn(ui, i, cell.center(36.0, 36.0), 8.0);
        }
    }
}

pub fn size(_st: &State, _sh: &Shared, ctx: Ctx) -> (f32, f32) {
    (ctx.w, H)
}

fn quick_width(st: &State, sh: &Shared) -> f32 {
    let mut w = 8.0 + 16.0 + 8.0 + 16.0 + 8.0; // padding + net + gap + vol + padding
    if !st.in_use.microphone.is_empty() {
        w += 14.0 + 7.0;
    }
    if !st.in_use.camera.is_empty() {
        w += 14.0 + 7.0;
    }
    if let Some(b) = &st.battery {
        let pct = smooth_core::i18n::percent(b.percent);
        w += 8.0 + 17.0 + 3.0 + sh.measure(&pct, 12.0, 400, None).0.max(sh.measure("88%", 12.0, 400, None).0).ceil();
    }
    w.ceil()
}

fn clock_width(st: &State, sh: &Shared) -> f32 {
    let day = Date::of(st.now);
    let time = st.clock(minutes(st.now));
    let time_like = st.clock(20 * 60);
    let date = short_date(day);
    let tw = sh.measure(&time, 12.0, 600, None).0.max(sh.measure(&time_like, 12.0, 600, None).0);
    let dw = sh.measure(&date, 11.5, 400, None).0;
    let bell = 24.0;
    (8.0 + tw.max(dw).ceil() + 8.0 + bell + 6.0).ceil()
}

fn show_layout(st: &State) -> bool {
    st.layout.is_some() && (st.layouts.len() > 1 || st.cfg.bar.order.contains(&smooth_core::config::Island::Keyboard))
}

fn layout_width(st: &State, sh: &Shared) -> f32 {
    if !show_layout(st) {
        return 0.0;
    }
    let code = st.layout.as_ref().map_or("", |l| l.code.as_str());
    (sh.measure(code, 12.0, 600, None).0.ceil() + 14.0).max(34.0)
}

fn weather_width(st: &State, sh: &Shared) -> f32 {
    let Some(w) = &st.weather else { return 0.0 };
    let t = degrees(st, w.temp);
    let gw = sh.measure(sky_glyph(w.sky, w.day), 13.5, 400, None).0.ceil().max(18.0);
    (8.0 + gw + 5.0 + sh.measure(&t, 12.5, 600, None).0.ceil() + 8.0).ceil()
}

/// How many app icons fit in the taskbar between Start and the right-side system area.
pub fn fit_apps(st: &State, sh: &Shared, ctx: Ctx) -> usize {
    let (on_bar, overflow) = split_tray(st, max_tray_width(ctx.w));
    let tray_w = on_bar.len() as f32 * TRAY_SLOT + if overflow.is_empty() { 0.0 } else { CHEVRON_W };
    let lw = layout_width(st, sh);
    let layout_gap = if lw > 0.0 { lw + 2.0 } else { 0.0 };
    let right_w = DESKTOP_W + 4.0 + clock_width(st, sh) + 2.0 + quick_width(st, sh) + 2.0 + layout_gap + tray_w + 8.0;
    let left_start = PAD_X + START_W + 4.0;
    let room = (ctx.w - left_start - right_w).max(0.0);
    let count = st.tasks_on(ctx.monitor).len();
    smooth_core::layout::fit_apps(count, SLOT, 0.0, room)
}

pub fn draw(ui: &mut Ui) {
    let (st, ctx, c) = (ui.st, ui.ctx, ui.c);
    let sh = ui.p.shared();
    let area = ui.p.area();
    let day = Date::of(st.now);

    // ── Left: Start button ─────────────────────────────────────────────
    let start_r = rect(PAD_X, BTN_Y, START_W, BTN_H);
    let icon_sz = st.cfg.bar.icon_size.min(26.0);
    let mark_sz = icon_sz.clamp(22.0, 24.0);
    ui.out.sprites.push(Sprite { key: START_KEY.into(), r: start_r.center(mark_sz, mark_sz), draw: Drawn::WinMark, magnify: false });
    let s = ui.spot(start_r, tr("Start"), BTN_R, Act::Toggle(What::Start));
    s.alt = Act::Open(What::Menu(Menu::Power));
    s.tip = Some(tr("Start").into());

    // ── Right section (laid out right-to-left) ─────────────────────────
    let mut rx = area.w;

    // 1. Show desktop sliver (far right corner, exact Windows 11 detail)
    rx -= DESKTOP_W;
    let desk_r = rect(rx, 0.0, DESKTOP_W, H);
    ui.p.fill(rect(desk_r.x, 14.0, 1.0, H - 28.0), 0.0, c.line);
    let s = ui.spot(desk_r, tr("Show desktop"), 0.0, Act::ShowDesktop);
    s.tip = Some(tr("Show desktop").into());
    rx -= 4.0;

    // 2. Clock + Date + Notification Center
    let cw = clock_width(st, sh);
    rx -= cw;
    let clock_r = rect(rx, BTN_Y, cw, BTN_H);
    let unread = st.unread();
    let dnd = st.cfg.alerts.do_not_disturb;
    let clock_detail = {
        let base = format!("{}, {}", smooth_core::i18n::long_date(day), st.clock(minutes(st.now)));
        if unread > 0 { format!("{base} · {unread}") } else { base }
    };
    let s = ui.spot(clock_r, tr("Notifications"), BTN_R, Act::Notifications);
    s.alt = Act::Open(What::Menu(Menu::Bar));
    s.detail = clock_detail;

    let bell_r = rect(clock_r.right() - 28.0, clock_r.y, 22.0, BTN_H);
    let text_right = bell_r.x - 6.0;
    let text_w = (text_right - clock_r.x - 4.0).max(1.0);
    let time_s = st.clock(minutes(st.now));
    let date_s = short_date(day);
    ui.right(&time_s, rect(clock_r.x + 4.0, clock_r.y + 4.0, text_w, 16.0), 12.0, 600, c.text);
    ui.right(&date_s, rect(clock_r.x + 4.0, clock_r.y + 20.0, text_w, 16.0), 11.5, 400, c.dim);
    let bell_col = if dnd { c.faint } else if unread > 0 { c.text } else { c.dim };
    ui.p.icon(if dnd { g::MOON } else { g::BELL }, bell_r, 14.5, bell_col);
    if unread > 0 && !dnd {
        let badge_s = if unread > 99 { "99+".to_string() } else { unread.to_string() };
        let bw = sh.measure(&badge_s, 9.5, 700, None).0.ceil().max(8.0) + 6.0;
        let br = rect(bell_r.right() - bw + 3.0, bell_r.y + 5.0, bw, 14.0);
        ui.p.fill(br, 7.0, c.accent);
        ui.center(&badge_s, br, 9.5, 700, c.on_accent);
    }
    rx -= 2.0;

    // 3. Quick settings (privacy + network + volume + battery)
    let qw = quick_width(st, sh);
    rx -= qw;
    let quick_r = rect(rx, BTN_Y, qw, BTN_H);
    let quick_detail = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
    let s = ui.spot(quick_r, tr("Quick settings"), BTN_R, Act::Toggle(What::Quick(Quick::Main)));
    s.alt = Act::Open(What::Menu(Menu::Bar));
    s.detail = quick_detail;
    let mut qx = quick_r.x + 8.0;
    if !st.in_use.microphone.is_empty() {
        ui.p.icon(g::MIC, rect(qx, quick_r.y, 14.0, BTN_H), 13.0, c.warn);
        qx += 21.0;
    }
    if !st.in_use.camera.is_empty() {
        ui.p.icon(g::CAMERA, rect(qx, quick_r.y, 14.0, BTN_H), 13.0, c.good);
        qx += 21.0;
    }
    ui.p.icon(net_glyph(st), rect(qx, quick_r.y, 16.0, BTN_H), 15.0, if st.net.online { c.text } else { c.dim });
    qx += 24.0;
    ui.p.icon(volume_glyph(st), rect(qx, quick_r.y, 16.0, BTN_H), 15.0, if st.sound.muted { c.dim } else { c.text });
    qx += 24.0;
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), rect(qx, quick_r.y, 17.0, BTN_H), 16.5, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
        qx += 20.0;
        let pct = smooth_core::i18n::percent(b.percent);
        let pw = sh.measure(&pct, 12.0, 400, None).0.max(sh.measure("88%", 12.0, 400, None).0).ceil();
        ui.text(&pct, rect(qx, quick_r.y, pw, BTN_H), 12.0, 400, c.dim);
    }
    rx -= 2.0;

    // 3b. Keyboard layout indicator (Windows 11 spot: between tray and Quick settings)
    if show_layout(st) {
        let l = st.layout.as_ref().unwrap();
        let lw = layout_width(st, sh);
        rx -= lw;
        let lr = rect(rx, BTN_Y, lw, BTN_H);
        let s = ui.spot(lr, tr("Keyboard layout"), BTN_R, Act::Open(What::Menu(Menu::Keyboard)));
        s.detail = l.name.clone();
        s.tip = Some(l.name.clone());
        ui.center(&l.code, lr, 12.0, 600, c.text);
        rx -= 2.0;
    }

    // 4. Windows-style System Tray: pinned icons + overflow chevron
    let (on_bar, overflow) = split_tray(st, max_tray_width(ctx.w));
    for &i in on_bar.iter().rev() {
        rx -= TRAY_SLOT;
        tray_btn(ui, i, rect(rx, BTN_Y, TRAY_SLOT, BTN_H), BTN_R);
    }
    if !overflow.is_empty() {
        rx -= CHEVRON_W;
        let chev_r = rect(rx, BTN_Y, CHEVRON_W, BTN_H);
        let glyph = if st.cfg.bar.edge == Edge::Bottom { g::UP } else { g::DOWN };
        ui.p.icon(glyph, chev_r, 12.0, c.dim);
        let s = ui.spot(chev_r, tr("Show hidden icons"), BTN_R, Act::Toggle(What::TrayOverflow));
        s.tip = Some(tr("Show hidden icons").into());
    }
    rx -= 6.0;

    // ── Left: App buttons ──────────────────────────────────────────────
    let mut ax = start_r.right() + 4.0;
    let tasks = st.tasks_on(ctx.monitor);
    let max_apps = fit_apps(st, sh, ctx);
    let n = tasks.len().min(max_apps);
    for t in &tasks[..n] {
        let r = rect(ax, BTN_Y, SLOT, BTN_H);
        let name = st.app_name(&t.id);
        let on = t.windows.contains(&st.active);
        let alert = st.alert(t);
        let btn = r.inset(1.0, 1.0);
        if alert {
            ui.out.sprites.push(Sprite { key: format!("bg:{}", t.id), r: btn, draw: Drawn::Tile(c.warn.alpha(0.16), c.warn.alpha(0.28), BTN_R), magnify: false });
        } else if on {
            let (bg, rim) = if c.dark {
                (Color::WHITE.alpha(0.09), Color::WHITE.alpha(0.08))
            } else {
                (Color::WHITE.alpha(0.58), Color::BLACK.alpha(0.06))
            };
            ui.out.sprites.push(Sprite { key: format!("bg:{}", t.id), r: btn, draw: Drawn::Tile(bg, rim, BTN_R), magnify: false });
        }
        let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
        let s = ui.spot(btn, &format!("{name}{open}"), BTN_R, Act::App(t.id.clone()));
        s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
        s.tip = Some(name.clone());
        s.drag = Some(t.id.clone());
        s.pic = s.drag.clone();
        let ir = rect(r.cx() - icon_sz / 2.0, r.cy() - icon_sz / 2.0 - 1.0, icon_sz, icon_sz);
        let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
        let draw = match ui.st.icon(key) {
            Some(b) => Drawn::Icon(b, 1.0),
            None => Drawn::Letter(name),
        };
        ui.out.sprites.push(Sprite { key: t.id.clone(), r: ir, draw, magnify: false });
        if !t.windows.is_empty() {
            let iw = if on || alert {
                16.0
            } else if t.windows.len() > 1 {
                10.0
            } else {
                6.0
            };
            let col = if alert {
                c.warn
            } else if on {
                c.accent
            } else {
                c.faint
            };
            ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - iw / 2.0, btn.bottom() - 4.0, iw, 3.0), draw: Drawn::Dot(col), magnify: false });
        }
        ax += SLOT;
    }
    if n < tasks.len() {
        let r = rect(ax, BTN_Y, SLOT, BTN_H);
        let alert = tasks[n..].iter().any(|t| st.alert(t));
        ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
        ui.spot(r.inset(1.0, 0.0), tr("More apps"), BTN_R, Act::Toggle(What::Widget(smooth_core::config::Island::Apps)));
        ax += SLOT;
    }

    // ── Optional compact weather chip (right side, before tray) ────────
    // Transient alerts/feedback (volume, login code, toast, screenshot) always reserve room
    // first so they never get crowded out by passive system-stats widgets.
    let pill_is_transient = matches!(st.pill(), Pill::Volume | Pill::Code | Pill::Toast | Pill::Shot);
    let mut reserve_chip = if pill_is_transient {
        let max_room = (rx - ax - 10.0).max(0.0);
        if max_room >= 120.0 {
            status_chip_width(st, sh, max_room)
        } else {
            0.0
        }
    } else {
        0.0
    };
    if reserve_chip > 0.0 {
        reserve_chip += 6.0;
    }

    let spare = (rx - ax - reserve_chip).max(0.0);
    if st.weather.is_some() {
        let ww = weather_width(st, sh);
        if spare >= ww + 8.0 {
            rx -= ww;
            let wr = rect(rx, BTN_Y, ww, BTN_H);
            let w = st.weather.as_ref().unwrap();
            let temp = degrees(st, w.temp);
            let gl = sky_glyph(w.sky, w.day);
            let gw = sh.measure(gl, 13.5, 400, None).0.ceil().max(18.0);
            let s = ui.spot(wr, tr("Weather"), BTN_R, Act::Toggle(What::Weather));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.detail = temp.clone();
            ui.text(gl, rect(wr.x + 8.0, wr.y, gw + 2.0, BTN_H), 13.5, 400, c.text);
            ui.text(&temp, rect(wr.x + 8.0 + gw + 5.0, wr.y, ww - 16.0 - gw - 5.0, BTN_H), 12.5, 600, c.text);
            rx -= 4.0;
        }
    }

    // ── Optional reorderable right-zone modules (Memory, CPU, Disk, Network, AI, GitHub, Screen time, Wallpaper, ongoing Media/Timer pill)
    let pill_is_ongoing = matches!(st.pill(), Pill::Media | Pill::Timer);
    let mut widget_room = (rx - ax - reserve_chip - 10.0).max(0.0);
    let mut chips: Vec<(Island, f32)> = Vec::new();
    for i in zone_islands(st, pill_is_ongoing) {
        let cw = if i == Island::Pill {
            status_chip_width(st, sh, widget_room.max(0.0))
        } else {
            island_chip_width(st, sh, day, i)
        };
        if cw <= 0.0 {
            continue;
        }
        let need = cw + if chips.is_empty() { 8.0 } else { 4.0 };
        if widget_room >= need {
            widget_room -= need;
            chips.push((i, cw));
        }
    }
    if !chips.is_empty() {
        let total_w: f32 = chips.iter().map(|(_, w)| *w).sum::<f32>() + (chips.len() - 1) as f32 * 4.0;
        // Subtle separator between optional widgets and weather/tray.
        ui.p.fill(rect(rx - 2.0, BTN_Y + 10.0, 1.0, BTN_H - 20.0), 0.0, c.line);
        rx -= 6.0;
        let zone_right = rx;
        let zone_left = zone_right - total_w;
        let mut wx = zone_left;
        let mut held_draw: Option<(Island, Rect)> = None;
        for (i, cw) in chips {
            let slot_r = rect(wx, BTN_Y, cw, BTN_H);
            if let Some((held_i, target_cx)) = st.held_mod.filter(|(h, _)| *h == i) {
                let x = (target_cx - cw / 2.0).clamp(zone_left, (zone_right - cw).max(zone_left));
                held_draw = Some((held_i, rect(x, BTN_Y, cw, BTN_H)));
            } else if i == Island::Pill {
                draw_ongoing_pill(ui, slot_r, false);
            } else {
                draw_island_chip(ui, day, i, slot_r, false);
            }
            wx += cw + 4.0;
        }
        if let Some((held_i, held_r)) = held_draw {
            if held_i == Island::Pill {
                draw_ongoing_pill(ui, held_r, true);
            } else {
                draw_island_chip(ui, day, held_i, held_r, true);
            }
        }
        rx -= total_w + 4.0;
    }

    // ── Transient inline status chip (volume / code / toast / shot)
    if pill_is_transient {
        let room = (rx - ax - 10.0).max(0.0);
        if room >= 120.0 {
            draw_status_chip(ui, rx, room);
        }
    }
}

fn zone_islands(st: &State, include_pill: bool) -> impl Iterator<Item = Island> + '_ {
    st.cfg.bar.order.iter().copied().filter(move |i| {
        matches!(
            i,
            Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::Ai | Island::Github | Island::ScreenTime | Island::Wallpaper
        ) || (include_pill && *i == Island::Pill)
    })
}

#[cfg(test)]
fn extra_islands(st: &State) -> impl Iterator<Item = Island> + '_ {
    zone_islands(st, false)
}

fn sized_w(sh: &Shared, s: &str, like: &str, size: f32, weight: u16) -> f32 {
    sh.measure(s, size, weight, None).0.max(sh.measure(like, size, weight, None).0).ceil() + 1.0
}

fn island_chip_width(st: &State, sh: &Shared, day: Date, i: Island) -> f32 {
    let w = match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            8.0 + 20.0 + 6.0 + sized_w(sh, &percent(v), "88%", 12.0, 600) + 5.0 + sized_w(sh, &bytes(s.mem_used), &bytes(s.mem_total), 11.5, 400) + 8.0
        }
        Island::Cpu => {
            8.0 + 15.0 + 5.0 + sized_w(sh, &percent(st.stats.cpu), "88%", 12.0, 600) + 6.0 + 40.0 + 8.0
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    8.0 + 20.0 + 6.0 + sh.measure(&bytes(d.free), 12.0, 600, None).0.ceil() + 1.0 + 4.0 + sh.measure(tr("free"), 11.5, 400, None).0.ceil() + 1.0 + 8.0
                }
                DiskShows::Activity => 8.0 + 20.0 + 6.0 + sized_w(sh, &percent(d.busy), "88%", 12.0, 600) + 8.0,
            }
        }
        Island::Network => {
            let down = sized_w(sh, &speed(st.stats.down), "88.8 MB/s", 11.5, 400);
            let up = sized_w(sh, &speed(st.stats.up), "88.8 MB/s", 11.5, 400);
            let arr = sh.measure("↓", 12.0, 600, None).0.ceil() + 1.0;
            8.0 + arr + 3.0 + down + 6.0 + arr + 3.0 + up + 8.0
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                38.0
            } else {
                let mut inner = 0.0;
                let mut any = false;
                for (p, win) in on_bar(st) {
                    if any {
                        inner += 9.0;
                    }
                    any = true;
                    let shown = cfg.shown(win.used / 100.0);
                    inner += 18.0 + 5.0;
                    if cfg.detail == Detail::Names {
                        inner += sh.measure(&p.name, 11.5, 400, None).0.ceil() + 1.0 + 4.0;
                    }
                    inner += sized_w(sh, &percent(shown), "88%", 12.0, 600);
                }
                if !any {
                    inner = 15.0 + 5.0 + sh.measure(tr("AI limits"), 11.5, 400, None).0.ceil() + 1.0;
                }
                8.0 + inner + 8.0
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            8.0 + 14.0 + 5.0 + sh.measure(&today.to_string(), 12.0, 600, None).0.ceil() + 1.0 + 6.0 + 7.0 * 8.0 + 6.0 * 2.0 + 8.0
        }
        Island::ScreenTime => {
            let n = st.screen.top(day, 3).len();
            let icons = if n > 0 { n as f32 * 18.0 + (n - 1) as f32 * 2.0 + 5.0 } else { 0.0 };
            8.0 + icons + sh.measure(&span(st.screen.total(day)), 12.0, 600, None).0.ceil() + 1.0 + 8.0
        }
        Island::Wallpaper => 66.0,
        _ => 0.0,
    };
    w.ceil()
}

fn held_fill(c: &smooth_core::color::Palette) -> Color {
    if c.dark {
        c.solid.mix(Color::WHITE, 0.08).alpha(0.92)
    } else {
        c.solid.alpha(0.94)
    }
}

fn draw_island_chip(ui: &mut Ui, day: Date, i: Island, r: Rect, held: bool) {
    let (st, c) = (ui.st, ui.c);
    let sh = ui.p.shared();
    if held {
        ui.p.fill(r, BTN_R, held_fill(&c));
        ui.p.stroke(r, BTN_R, 1.0, c.accent.alpha(0.55));
    }
    let name = super::settings::island_name(i);
    let s = ui.spot(r, name, BTN_R, Act::Toggle(What::Widget(i)));
    s.alt = Act::Open(What::Menu(Menu::Bar));
    s.detail = detail(st, i);
    s.drag = Some(mod_key(i));
    if i == Island::Ai && st.cfg.ai.detail == Detail::Rings && !s.detail.is_empty() {
        s.tip = Some(s.detail.clone());
    }
    let mut x = r.x + 8.0;
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            ui.p.ring(x + 10.0, r.cy(), 9.5, 2.2, v, load_color(&c, v), c.track);
            ui.p.icon(g::MEMORY, rect(x, r.y, 20.0, r.h), 9.0, c.dim);
            x += 26.0;
            let pct = percent(v);
            let pw = sized_w(sh, &pct, "88%", 12.0, 600);
            ui.text(&pct, rect(x, r.y, pw, r.h), 12.0, 600, c.text);
            x += pw + 5.0;
            let used = bytes(s.mem_used);
            let uw = sized_w(sh, &used, &bytes(s.mem_total), 11.5, 400);
            ui.text(&used, rect(x, r.y, uw, r.h), 11.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            ui.p.icon(g::CPU, rect(x, r.y, 15.0, r.h), 14.0, c.dim);
            x += 20.0;
            let pct = percent(v);
            let pw = sized_w(sh, &pct, "88%", 12.0, 600);
            ui.text(&pct, rect(x, r.y, pw, r.h), 12.0, 600, c.text);
            x += pw + 6.0;
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 30 {
                h.insert(0, 0.0);
            }
            ui.p.chart(rect(x, r.cy() - 8.0, 40.0, 16.0), &h[h.len() - 30..], 1.5, load_color(&c, v), true);
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    ui.p.ring(x + 10.0, r.cy(), 9.5, 2.2, v, load_color(&c, v), c.track);
                    ui.p.icon(g::DISK, rect(x, r.y, 20.0, r.h), 9.0, c.dim);
                    x += 26.0;
                    let free = bytes(d.free);
                    let fw = sh.measure(&free, 12.0, 600, None).0.ceil() + 1.0;
                    ui.text(&free, rect(x, r.y, fw, r.h), 12.0, 600, c.text);
                    x += fw + 4.0;
                    let lbl = tr("free");
                    ui.text(lbl, rect(x, r.y, sh.measure(lbl, 11.5, 400, None).0.ceil() + 1.0, r.h), 11.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    ui.p.ring(x + 10.0, r.cy(), 9.5, 2.2, d.busy, load_color(&c, d.busy), c.track);
                    ui.p.icon(g::DISK, rect(x, r.y, 20.0, r.h), 9.0, c.dim);
                    x += 26.0;
                    let pct = percent(d.busy);
                    ui.text(&pct, rect(x, r.y, sized_w(sh, &pct, "88%", 12.0, 600), r.h), 12.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            let arr_w = sh.measure("↓", 12.0, 600, None).0.ceil() + 1.0;
            for (idx, (glyph, v)) in [("↓", st.stats.down), ("↑", st.stats.up)].into_iter().enumerate() {
                ui.text(glyph, rect(x, r.y, arr_w, r.h), 12.0, 600, c.accent);
                x += arr_w + 3.0;
                let sp = speed(v);
                let sw = sized_w(sh, &sp, "88.8 MB/s", 11.5, 400);
                ui.text(&sp, rect(x, r.y, sw, r.h), 11.5, 400, c.text);
                x += sw + if idx == 0 { 6.0 } else { 0.0 };
            }
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                for (k, (_, win)) in on_bar(st).take(3).enumerate() {
                    let v = win.used / 100.0;
                    ui.p.ring(r.cx(), r.cy(), 10.0 - 3.3 * k as f32, 2.1, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                }
                return;
            }
            let mut any = false;
            for (p, win) in on_bar(st) {
                if any {
                    x += 9.0;
                }
                any = true;
                let v = win.used / 100.0;
                let shown = cfg.shown(v);
                ui.p.ring(x + 9.0, r.cy(), 7.8, 2.5, shown, load_color(&c, v), load_track(&c, v));
                x += 23.0;
                if cfg.detail == Detail::Names {
                    let nw = sh.measure(&p.name, 11.5, 400, None).0.ceil() + 1.0;
                    ui.text(&p.name, rect(x, r.y, nw, r.h), 11.5, 400, c.dim);
                    x += nw + 4.0;
                }
                let pct = percent(shown);
                let pw = sized_w(sh, &pct, "88%", 12.0, 600);
                ui.text(&pct, rect(x, r.y, pw, r.h), 12.0, 600, c.text);
                x += pw;
            }
            if !any {
                ui.p.icon(g::BOLT, rect(x, r.y, 15.0, r.h), 13.5, c.dim);
                x += 20.0;
                let lbl = tr("AI limits");
                ui.text(lbl, rect(x, r.y, sh.measure(lbl, 11.5, 400, None).0.ceil() + 1.0, r.h), 11.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            ui.p.icon(g::CODE, rect(x, r.y, 14.0, r.h), 13.0, c.dim);
            x += 19.0;
            let ts = today.to_string();
            let tw = sh.measure(&ts, 12.0, 600, None).0.ceil() + 1.0;
            ui.text(&ts, rect(x, r.y, tw, r.h), 12.0, 600, c.text);
            x += tw + 6.0;
            for k in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-k)).map_or(0, |d| d.1);
                ui.p.fill(rect(x, r.cy() - 4.0, 8.0, 8.0), 2.5, level_color(&c, level));
                x += 10.0;
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                ui.picture(&IconRef::App(id), rect(x, r.cy() - 9.0, 18.0, 18.0));
                x += 20.0;
            }
            if !st.screen.top(day, 1).is_empty() {
                x += 3.0;
            }
            let total = span(st.screen.total(day));
            ui.text(&total, rect(x, r.y, sh.measure(&total, 12.0, 600, None).0.ceil() + 1.0, r.h), 12.0, 600, c.text);
        }
        Island::Wallpaper => {
            let pr = rect(r.x + 5.0, r.cy() - 14.0, 56.0, 28.0);
            match &st.wallpaper {
                Some(b) => ui.p.image(b, pr, 5.0, 1.0),
                None => ui.p.fill(pr, 5.0, c.track),
            }
        }
        _ => {}
    }
}

fn status_chip_width(st: &State, sh: &Shared, room: f32) -> f32 {
    match st.pill() {
        Pill::Idle | Pill::Next(..) | Pill::Agents => 0.0,
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            let pct = percent(v);
            let pw = sh.measure(&pct, 12.0, 600, None).0.max(sh.measure("100%", 12.0, 600, None).0).ceil();
            let bar_w = (room - 50.0 - pw).clamp(36.0, 96.0);
            let w = 10.0 + 18.0 + 8.0 + bar_w + 8.0 + pw + 10.0;
            if w <= room { w } else { 0.0 }
        }
        Pill::Code => {
            let Some(k) = &st.code else { return 0.0 };
            let tw = sh.measure(&spaced(&k.digits), 13.0, 600, None).0.ceil();
            let w = 10.0 + 16.0 + 6.0 + tw + 8.0 + 16.0 + 10.0;
            if w <= room { w } else { 0.0 }
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return 0.0 };
            let left = t.left().as_secs_f32();
            let tw = sh.measure(&countdown(left.ceil() as i64), 12.5, 600, None).0.max(sh.measure(&countdown(t.total), 12.5, 600, None).0).ceil() + 2.0;
            let w = 8.0 + 22.0 + 6.0 + tw + 6.0 + 26.0 + 4.0;
            if w <= room { w } else { 0.0 }
        }
        Pill::Media => {
            let Some(t) = &st.track else { return 0.0 };
            let tw = sh.measure(&t.title, 12.0, 600, None).0.ceil().clamp(40.0, 150.0);
            let w = (6.0 + 26.0 + 8.0 + tw + 10.0 + 22.0 + 10.0).min(room);
            if w >= 120.0 { w } else { 0.0 }
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return 0.0 };
            let label = if n.title.is_empty() { &n.app } else { &n.title };
            let tw = sh.measure(label, 12.0, 600, None).0.ceil().clamp(60.0, 200.0);
            let w = (8.0 + 22.0 + 8.0 + tw + 8.0 + 24.0 + 6.0).min(room);
            if w >= 120.0 { w } else { 0.0 }
        }
        Pill::Shot => {
            let Some(_) = st.shot else { return 0.0 };
            let tw = sh.measure(tr("Screenshot"), 12.0, 600, None).0.ceil();
            let w = 8.0 + 26.0 + 8.0 + tw + 12.0;
            if w <= room { w } else { 0.0 }
        }
    }
}

fn draw_ongoing_pill(ui: &mut Ui, slot_r: Rect, held: bool) {
    let (st, c) = (ui.st, ui.c);
    let sh = ui.p.shared();
    let r = slot_r.inset(0.0, 3.0);
    let fill = if held { held_fill(&c) } else { c.card };
    match st.pill() {
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            let txt = countdown(left.ceil() as i64);
            let tw = sh.measure(&txt, 12.5, 600, None).0.max(sh.measure(&countdown(t.total), 12.5, 600, None).0).ceil() + 2.0;
            ui.p.fill(r, BTN_R, fill);
            if held {
                ui.p.stroke(r, BTN_R, 1.0, c.accent.alpha(0.55));
            }
            ui.spot(r, tr("Home"), BTN_R, Act::Toggle(What::Home)).drag = Some(mod_key(Island::Pill));
            let ring_r = rect(r.x + 8.0, r.y, 20.0, r.h);
            ui.p.ring(ring_r.cx(), ring_r.cy(), 8.5, 2.2, left / t.total.max(1) as f32, c.accent, c.track);
            ui.text(&txt, rect(ring_r.right() + 6.0, r.y, tw, r.h), 12.5, 600, c.text);
            let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
            ui.icon_button(rect(r.right() - 28.0, r.y + 4.0, 24.0, r.h - 8.0), gl, l, Act::TimerPause);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            ui.p.fill(r, BTN_R, fill);
            if held {
                ui.p.stroke(r, BTN_R, 1.0, c.accent.alpha(0.55));
            }
            let s = ui.spot(r, &format!("{} – {}", t.title, t.artist), BTN_R, Act::Toggle(What::Home));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.drag = Some(mod_key(Island::Pill));
            let cover_r = rect(r.x + 5.0, r.cy() - 12.0, 24.0, 24.0);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, cover_r, 5.0, 1.0),
                None => ui.picture(&IconRef::App(t.app.clone()), cover_r),
            }
            let text_w = (r.w - 40.0 - 30.0).max(20.0);
            let style = Ui::style(12.0, 600, c.text, Align::Left);
            ui.p.text(&t.title, rect(cover_r.right() + 8.0, r.y, text_w, r.h), style);
            ui.out.wave = Some((rect(r.right() - 28.0, r.cy() - 8.0, 20.0, 16.0), music_color(st)));
        }
        _ => {}
    }
}

fn draw_status_chip(ui: &mut Ui, right_x: f32, room: f32) {
    let (st, c) = (ui.st, ui.c);
    let sh = ui.p.shared();
    match st.pill() {
        Pill::Idle | Pill::Next(..) | Pill::Agents | Pill::Timer | Pill::Media => {}
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            let pct = percent(v);
            let pw = sh.measure(&pct, 12.0, 600, None).0.max(sh.measure("100%", 12.0, 600, None).0).ceil();
            let bar_w = (room - 50.0 - pw).clamp(36.0, 96.0);
            let w = 10.0 + 18.0 + 8.0 + bar_w + 8.0 + pw + 10.0;
            if w > room {
                return;
            }
            let r = rect(right_x - w, BTN_Y + 3.0, w, BTN_H - 6.0);
            ui.p.fill(r, BTN_R, c.card);
            let mut x = r.x + 10.0;
            ui.p.icon(volume_glyph(st), rect(x, r.y, 16.0, r.h), 14.5, c.text);
            x += 24.0;
            let bar = rect(x, r.cy() - 2.5, bar_w, 5.0);
            ui.p.fill(bar, 2.5, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(if v > 0.0 { 5.0 } else { 0.0 }), bar.h), 2.5, c.accent);
            x += bar_w + 8.0;
            ui.text(&pct, rect(x, r.y, pw, r.h), 12.0, 600, c.text);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            let txt = spaced(&k.digits);
            let tw = sh.measure(&txt, 13.0, 600, None).0.ceil();
            let w = 10.0 + 16.0 + 6.0 + tw + 8.0 + 16.0 + 10.0;
            if w > room {
                return;
            }
            let r = rect(right_x - w, BTN_Y + 3.0, w, BTN_H - 6.0);
            ui.p.fill(r, BTN_R, c.card);
            ui.spot(r, &format!("{}: {}", tr("Copy"), k.digits), BTN_R, Act::CopyCode);
            ui.p.icon(g::KEY, rect(r.x + 10.0, r.y, 14.0, r.h), 13.0, c.dim);
            ui.text(&txt, rect(r.x + 30.0, r.y, tw + 2.0, r.h), 13.0, 600, c.text);
            ui.p.icon(if k.copied { g::CHECK } else { g::COPY }, rect(r.right() - 24.0, r.y, 14.0, r.h), 13.0, if k.copied { c.good } else { c.dim });
        }
        Pill::Toast => {
            let Some(Toast { note: n, to, .. }) = &st.toast else { return };
            let label = if n.title.is_empty() { &n.app } else { &n.title };
            let tw = sh.measure(label, 12.0, 600, None).0.ceil().clamp(60.0, 200.0);
            let w = (8.0 + 22.0 + 8.0 + tw + 8.0 + 24.0 + 6.0).min(room);
            if w < 120.0 {
                return;
            }
            let r = rect(right_x - w, BTN_Y + 3.0, w, BTN_H - 6.0);
            ui.p.fill(r, BTN_R, c.card);
            let act = match to {
                To::Sender => Act::NoteOpen(n.id),
                To::Thread(id) => Act::Agent(id.clone()),
                To::Update => Act::Open(What::Update),
            };
            ui.spot(r, label, BTN_R, act);
            let ir = rect(r.x + 8.0, r.cy() - 11.0, 22.0, 22.0);
            if !n.aumid.is_empty() || n.face.is_some() {
                ui.sender(n, ir);
            } else {
                ui.p.icon(g::BELL, ir, 14.0, c.accent);
            }
            ui.text(label, rect(ir.right() + 8.0, r.y, (r.w - 66.0).max(20.0), r.h), 12.0, 600, c.text);
            ui.icon_button(rect(r.right() - 28.0, r.y + 4.0, 24.0, r.h - 8.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        }
        Pill::Shot => {
            let Some(shot) = st.shot else { return };
            let title = tr("Screenshot");
            let tw = sh.measure(title, 12.0, 600, None).0.ceil();
            let w = 8.0 + 26.0 + 8.0 + tw + 12.0;
            if w > room {
                return;
            }
            let r = rect(right_x - w, BTN_Y + 3.0, w, BTN_H - 6.0);
            ui.p.fill(r, BTN_R, c.card);
            let s = ui.spot(r, title, BTN_R, Act::Open(What::Shot));
            s.take = Some(shot.id);
            let pr = rect(r.x + 6.0, r.cy() - 11.0, 28.0, 22.0);
            match st.stash.get(shot.id).and_then(|i| i.face()).and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                Some(b) if !shot.away => ui.p.image(&b, pr, 5.0, 1.0),
                _ => ui.p.fill(pr, 5.0, c.track),
            }
            ui.text(title, rect(pr.right() + 8.0, r.y, tw + 2.0, r.h), 12.0, 600, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_tray(n: usize, pinned: &[usize]) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for i in 0..n {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:t{i}:0");
            icon.tip = format!("App {i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 16, h: 16, bgra: vec![255; 16 * 16 * 4] }.into());
            st.tray.push(icon);
        }
        for &i in pinned {
            st.cfg.bar.tray_pins.push(format!("app:t{i}:0"));
        }
        st
    }

    #[test]
    fn tray_splits_pinned_and_overflow_in_order() {
        let st = state_with_tray(5, &[3, 1]);
        let (bar, over) = split_tray(&st, 200.0);
        assert_eq!(bar, [3, 1]);
        assert_eq!(over, [0, 2, 4]);
    }

    #[test]
    fn narrow_taskbar_spills_extra_pins_into_overflow() {
        let st = state_with_tray(5, &[0, 1, 2, 3]);
        let (bar, over) = split_tray(&st, TRAY_SLOT * 2.0);
        assert_eq!(bar, [0, 1]);
        assert_eq!(over, [2, 3, 4]);
    }

    #[test]
    fn taskbar_inherits_windows_promoted_pins_until_customised() {
        let mut st = state_with_tray(3, &[]);
        st.windows_tray_pins = vec!["app:t2:0".into(), "app:t0:0".into()];
        // Default Islands mode does not inherit automatically.
        assert!(st.active_tray_pins().is_empty());
        st.cfg.bar.style = smooth_core::config::BarStyle::Taskbar;
        let (bar, over) = split_tray(&st, 200.0);
        assert_eq!(bar, [2, 0]);
        assert_eq!(over, [1]);
        // After explicit customisation (even removing all pins), stay with Smooth's list.
        st.cfg.bar.tray_pins_custom = true;
        assert!(st.active_tray_pins().is_empty());
    }

    #[test]
    fn taskbar_lists_enabled_extra_islands_in_order() {
        let mut st = state_with_tray(0, &[]);
        st.cfg.bar.order = vec![
            Island::Status,
            Island::Pill,
            Island::Apps,
            Island::Memory,
            Island::Cpu,
            Island::Keyboard,
            Island::Disk,
            Island::Network,
        ];
        let got: Vec<Island> = extra_islands(&st).collect();
        assert_eq!(got, vec![Island::Memory, Island::Cpu, Island::Disk, Island::Network]);
        let with_pill: Vec<Island> = zone_islands(&st, true).collect();
        assert_eq!(with_pill, vec![Island::Pill, Island::Memory, Island::Cpu, Island::Disk, Island::Network]);
    }

    #[test]
    fn mod_key_roundtrips_for_right_zone_modules() {
        for i in [
            Island::Memory,
            Island::Cpu,
            Island::Disk,
            Island::Network,
            Island::Ai,
            Island::Github,
            Island::ScreenTime,
            Island::Wallpaper,
            Island::Pill,
        ] {
            assert_eq!(parse_mod(&mod_key(i)), Some(i));
        }
        assert_eq!(parse_mod("MSEdge"), None);
        assert_eq!(parse_mod("mod:Apps"), None);
    }
}
