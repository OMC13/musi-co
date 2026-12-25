//! Colours, fonts, icons and the few drawing helpers everything else uses.
use eframe::egui::{self, *};
use musico_core::defs::defs;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

pub fn hex(s: &str) -> Color32 { Color32::from_hex(s).unwrap_or(Color32::GRAY) }
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 { a.lerp_to_gamma(b, t) }
pub fn alpha(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a) }

macro_rules! theme { ($($f:ident = $k:literal),* $(,)?) => {
    #[derive(Clone)]
    pub struct Theme { pub dark: bool, $(pub $f: Color32),* }
    impl Theme {
        fn read(v: &serde_json::Value) -> Theme { Theme { dark: v["dark"].as_bool().unwrap_or(true), $($f: hex(v[$k].as_str().unwrap_or("#888888"))),* } }
    }
} }
theme!(bg = "bg", bg2 = "bg2", panel = "panel", panel2 = "panel2", panel3 = "panel3", line = "line", line2 = "line2", text = "text", muted = "muted", dim = "dim",
    accent = "accent", accent2 = "accent2", ink = "ink", pulse = "pulse", amber = "amber", top1 = "top1", top2 = "top2", raise1 = "raise1", raise2 = "raise2", sink1 = "sink1", sink2 = "sink2",
    win = "win", whead1 = "whead1", whead2 = "whead2", ws1 = "ws1", ws2 = "ws2", step1 = "step1", step2 = "step2", step_alt1 = "stepAlt1", step_alt2 = "stepAlt2", step_on1 = "stepOn1", step_on2 = "stepOn2",
    cv_bg = "cvBg", row_a = "rowA", row_b = "rowB", grid_bar = "gridBar", grid_beat = "gridBeat", grid_line = "gridLine", ruler = "ruler", key_w = "keyW", key_b = "keyB", pr_black = "prBlack", pr_white = "prWhite", meter = "meter", lcd = "lcd");

thread_local! {
    static NOW: Cell<Option<&'static Theme>> = const { Cell::new(None) };
    static GRADS: RefCell<HashMap<(Color32, Color32), TextureHandle>> = RefCell::default();
    static ICONS: RefCell<HashMap<(String, u32), TextureHandle>> = RefCell::default();
}

/// The colours in use.
pub fn th() -> &'static Theme { NOW.get().expect("a theme is set at start") }

/// Draws with other colours until the ones it returns are put back.
pub fn dress(t: &'static Theme) -> &'static Theme { let old = th(); NOW.set(Some(t)); old }

/// How the window of an instrument looks: its colours, its name plate, and whether the plate is light.
pub struct Skin { pub theme: &'static Theme, pub plate: (Color32, Color32), pub ink: Color32 }
/// Background, plate, panels, accents and the ink on the plate.
const SKINS: [(&[&str], [&str; 9]); 9] = [
    (&["winds"], ["#4A2E17", "#2A190B", "#C68B4E", "#5A3416", "#4E3119", "#E9B872", "#F6D29A", "#F6E6CE", "#FFFFFF"]), (&["brass"], ["#3B2C08", "#1E1603", "#FFE9A3", "#C08A1C", "#3E300C", "#FFD166", "#FFE29A", "#FFF4D6", "#2A1A00"]),
    (&["strings"], ["#4A1E0D", "#260C04", "#B5532A", "#3E1406", "#4A1F0D", "#E4874E", "#F3B07E", "#FBE6D6", "#FFFFFF"]), (&["mallets"], ["#3A2618", "#1E130B", "#A45C2C", "#5C2F12", "#3C2718", "#F2A65A", "#FFC98F", "#FBEBDD", "#FFFFFF"]),
    (&["membrane"], ["#33271A", "#1A130C", "#F7E7C6", "#A98850", "#362A1A", "#E7C58F", "#F5DDB5", "#F7EBD8", "#2A1A08"]), (&["mezwed"], ["#0F3358", "#061A30", "#E70013", "#A3000E", "#0E3559", "#FF3B4A", "#FF7A84", "#F4F1EA", "#FFFFFF"]),
    (&["keys", "organ"], ["#22252C", "#14161B", "#2A2D35", "#121419", "#262A32", "#5BC0F8", "#9BDCFF", "#ECEAE4", "#FFFFFF"]), (&["pluck"], ["#2E2012", "#170F07", "#8C5A2B", "#4A2C12", "#32230F", "#2FD3B5", "#7FEBD6", "#F6E9D8", "#FFFFFF"]),
    (&["citra"], ["#2E2208", "#161003", "#FFD36B", "#E98A35", "#2F240A", "#FFB627", "#FFD36B", "#FFF4D6", "#2A1700"]),
];
const REAL: [&str; 9] = ["#33241A", "#16100B", "#8A5A32", "#4A2E18", "#251B12", "#E2A75C", "#F4C987", "#FBEEDC", "#FFF3E2"];
pub fn skin(kind: &str) -> Option<&'static Skin> {
    static ALL: std::sync::OnceLock<HashMap<&'static str, Skin>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| SKINS.iter().flat_map(|(ks, c)| ks.iter().map(move |k| (*k, c))).chain([("real", &REAL)]).map(|(k, c)| {
        let c = c.map(hex);
        let mut t = Theme::read(&defs().themes["musico"]);
        let dark = |x| mix(c[4], Color32::BLACK, x);
        (t.bg, t.bg2, t.win) = (c[1], c[1], c[0]);
        (t.panel, t.panel2, t.panel3) = (c[4], c[4], mix(c[4], Color32::WHITE, 0.08));
        (t.line, t.line2) = (dark(0.6), mix(c[4], c[7], 0.18));
        (t.text, t.muted, t.dim) = (c[7], mix(c[7], c[4], 0.3), mix(c[7], c[4], 0.5));
        (t.accent, t.accent2, t.ink) = (c[5], c[6], hex("#1A1206"));
        (t.raise1, t.raise2, t.sink1, t.sink2) = (mix(c[4], Color32::WHITE, 0.14), mix(c[4], Color32::WHITE, 0.04), dark(0.55), dark(0.4));
        (k, Skin { theme: Box::leak(Box::new(t)), plate: (c[2], c[3]), ink: c[8] })
    }).collect()).get(kind)
}

/// The colours of a theme as they are, for its picture in the settings.
pub fn theme_of(v: &serde_json::Value) -> Theme { Theme::read(v) }

pub fn set_theme(ctx: &Context, name: &str, accent: Option<Color32>) {
    let all = &defs().themes;
    let v = all.get(name).or_else(|| all.values().next()).expect("defs.json has themes");
    // a handful of small themes for the life of the app
    let mut t = Theme::read(v);
    if let Some(c) = accent {
        let bright = 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
        (t.accent, t.accent2, t.ink) = (c, mix(c, Color32::WHITE, 0.2), if bright > 110.0 { hex("#14110D") } else { Color32::WHITE });
    }
    let t: &'static Theme = Box::leak(Box::new(t));
    NOW.set(Some(t));
    ctx.set_theme(if t.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.dark_mode = t.dark;
        v.override_text_color = Some(t.text);
        v.panel_fill = t.bg; v.window_fill = t.panel; v.extreme_bg_color = t.sink1; v.faint_bg_color = t.bg2;
        v.window_stroke = Stroke::new(1.0, t.line2); v.window_corner_radius = 10.into(); v.menu_corner_radius = 8.into();
        v.window_shadow = Shadow { offset: [0, 8], blur: 26, spread: 0, color: Color32::from_black_alpha(110) }; v.popup_shadow = v.window_shadow;
        v.selection.bg_fill = alpha(t.accent, 0.55); v.selection.stroke = Stroke::new(1.0, t.accent);
        v.hyperlink_color = t.accent2;
        for (w, bg, line) in [(&mut v.widgets.noninteractive, t.panel, t.line2), (&mut v.widgets.inactive, t.raise2, t.line2), (&mut v.widgets.hovered, t.panel3, t.dim), (&mut v.widgets.active, t.accent, t.accent), (&mut v.widgets.open, t.panel3, t.dim)] {
            w.bg_fill = bg; w.weak_bg_fill = bg; w.bg_stroke = Stroke::new(1.0, line); w.fg_stroke = Stroke::new(1.0, t.text); w.corner_radius = 6.into(); w.expansion = 0.0;
        }
        s.spacing.button_padding = vec2(10.0, 5.0); s.spacing.item_spacing = vec2(8.0, 6.0); s.spacing.menu_margin = Margin::same(6);
        s.spacing.scroll = style::ScrollStyle { bar_width: 9.0, ..style::ScrollStyle::solid() };
        s.interaction.selectable_labels = false; s.interaction.tooltip_delay = 0.4;
        for (st, f) in &mut s.text_styles { f.size = match st { TextStyle::Heading => 18.0, TextStyle::Small => 11.0, _ => 13.0 }; }
    });
}

pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    for (n, b) in [("ui", &include_bytes!("../assets/Inter-Medium.ttf")[..]), ("bold", include_bytes!("../assets/Inter-Bold.ttf")), ("head", include_bytes!("../assets/SpaceGrotesk-Bold.ttf")), ("mono", include_bytes!("../assets/JetBrainsMono-SemiBold.ttf")), ("arabic", include_bytes!("../assets/IBMPlexSansArabic-Medium.ttf"))] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
    }
    // names in other scripts fall back to what Windows has
    let mut rest = vec!["arabic".to_string()];
    for file in ["segoeui.ttf", "msyh.ttc", "malgun.ttf", "seguisym.ttf"] {
        if let Some(b) = std::env::var_os("WINDIR").and_then(|w| std::fs::read(std::path::Path::new(&w).join("Fonts").join(file)).ok()) { f.font_data.insert(file.into(), Arc::new(FontData::from_owned(b))); rest.push(file.into()); }
    }
    let list = |first: &[&str]| first.iter().map(|s| s.to_string()).chain(rest.clone()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, list(&["ui"]));
    f.families.insert(FontFamily::Monospace, list(&["mono", "ui"]));
    f.families.insert(FontFamily::Name("bold".into()), list(&["bold"]));
    f.families.insert(FontFamily::Name("head".into()), list(&["head", "bold"]));
    ctx.set_fonts(f);
}
pub fn ui_font(s: f32) -> FontId { FontId::proportional(s) }
/// Headings.
pub fn head(s: f32) -> FontId { FontId::new(s, FontFamily::Name("head".into())) }
pub fn bold(s: f32) -> FontId { FontId::new(s, FontFamily::Name("bold".into())) }
pub fn mono(s: f32) -> FontId { FontId::monospace(s) }

/// One line of text, cut with "…" at `max` points.
pub fn line(p: &Painter, s: &str, font: FontId, c: Color32, max: f32) -> Arc<Galley> {
    let mut j = text::LayoutJob::single_section(s.into(), TextFormat::simple(font, c));
    j.wrap = text::TextWrapping { max_width: max.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.layout_job(j)
}
pub fn put(p: &Painter, pos: Pos2, a: Align2, s: &str, font: FontId, c: Color32) -> Rect { p.text(pos, a, s, font, c) }
/// Text inside `r`, held left, centre or right, and in the middle vertically.
pub fn put_in(p: &Painter, r: Rect, a: Align, s: &str, font: FontId, c: Color32) {
    let g = line(p, s, font, c, r.width());
    let at = Align2([a, Align::Center]).align_size_within_rect(g.size(), r).min;
    p.galley(at, g, c);
}

/// A box shaded from `a` at the top to `b` at the bottom.
pub fn shade(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, a: Color32, b: Color32) { p.add(shaded(p.ctx(), r, radius, a, b)); }
pub fn shaded(ctx: &Context, r: Rect, radius: impl Into<CornerRadius>, a: Color32, b: Color32) -> epaint::RectShape {
    let id = GRADS.with_borrow_mut(|g| g.entry((a, b)).or_insert_with(|| {
        let img = ColorImage::new([1, 32], (0..32).map(|i| mix(a, b, i as f32 / 31.0)).collect());
        ctx.load_texture("shade", img, TextureOptions::LINEAR)
    }).id());
    let uv = Rect::from_min_max(pos2(0.0, 0.5 / 32.0), pos2(1.0, 31.5 / 32.0));
    epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(id, uv)
}
/// A raised box (buttons, names) or a sunken one (displays, slots).
pub fn raised(p: &Painter, r: Rect, radius: u8, hot: bool) {
    let t = th();
    let (a, b) = if hot { (mix(t.raise1, t.text, 0.1), mix(t.raise2, t.text, 0.08)) } else { (t.raise1, t.raise2) };
    shade(p, r, radius, a, b);
    p.rect_stroke(r, radius, Stroke::new(1.0, t.line), StrokeKind::Outside);
    p.hline(r.left() + f32::from(radius) * 0.6..=r.right() - f32::from(radius) * 0.6, r.top() + 0.5, Stroke::new(1.0, alpha(t.text, 0.09)));
}
/// The light around something that is on.
pub fn glow(p: &Painter, r: Rect, radius: u8, c: Color32) { p.add(Shadow { offset: [0, 0], blur: 10, spread: 1, color: alpha(c, 0.32) }.as_shape(r, radius)); }
pub fn sunken(p: &Painter, r: Rect, radius: u8) {
    let t = th();
    shade(p, r, radius, t.sink1, t.sink2);
    p.rect_stroke(r, radius, Stroke::new(1.0, t.line), StrokeKind::Inside);
}

fn raster(name: &str, px: u32) -> Option<ColorImage> {
    use tiny_skia as sk;
    let mut pm = sk::Pixmap::new(px, px)?;
    if let Some(p) = crate::art::PARTS.iter().find(|x| x.0 == name) { for (d, w, a) in p.1 { trace(&mut pm, d, *w, *a)?; } }
    else {
        let g = EXTRA.iter().find(|x| x.0 == name).map(|x| (x.1, x.2)).or_else(|| defs().glyphs.get(name).map(|g| (g.d.as_str(), g.s)))?;
        trace(&mut pm, g.0, if g.1 { 1.9 } else { 0.0 }, 1.0)?;
    }
    Some(ColorImage::new([px as usize; 2], pm.pixels().iter().map(|c| Color32::from_white_alpha(c.alpha())).collect()))
}
/// Adds one path to an icon: a line of width `w`, or filled when that is 0. A strength below zero cuts it out.
fn trace(pm: &mut tiny_skia::Pixmap, d: &str, w: f32, strength: f32) -> Option<()> {
    use tiny_skia as sk;
    let mut b = sk::PathBuilder::new();
    for s in svgtypes::SimplifyingPathParser::from(d).flatten() {
        use svgtypes::SimplePathSegment::*;
        match s {
            MoveTo { x, y } => b.move_to(x as f32, y as f32),
            LineTo { x, y } => b.line_to(x as f32, y as f32),
            CurveTo { x1, y1, x2, y2, x, y } => b.cubic_to(x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32),
            Quadratic { x1, y1, x, y } => b.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            ClosePath => b.close(),
        }
    }
    let path = b.finish()?;
    let px = pm.width();
    let k = sk::Transform::from_scale(px as f32 / 24.0, px as f32 / 24.0);
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    paint.set_color(sk::Color::from_rgba(1.0, 1.0, 1.0, strength.abs())?);
    if strength < 0.0 { paint.blend_mode = sk::BlendMode::DestinationOut; }
    if w > 0.0 { pm.stroke_path(&path, &paint, &sk::Stroke { width: w, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() }, k, None); }
    else { pm.fill_path(&path, &paint, sk::FillRule::EvenOdd, k, None); }
    Some(())
}
/// Icons the old interface drew with its own markup.
const EXTRA: &[(&str, &str, bool)] = &[
    ("t:draw", "M4 20l1-4.5L16.5 4l3.5 3.5L8.5 19zM14 6.5L17.5 10", true), ("t:paint", "M20.5 3.5c-3 .8-8.5 6.2-10.5 9.5l1.8 1.8c3.3-2 8-7.8 8.7-11.3zM9 14c-2.5 0-3 1.8-3.2 3.5S4.5 20 3 20c3.5 1.5 8 .5 8-3.700", true),
    ("t:erase", "M8.5 19.5L3 14l9.5-9.5L20 12l-7.5 7.5zM8 9l7.5 7.500M12 19.500h8.500", true), ("t:mute", "M3 9.5v5h4l5 4.5V5L7 9.5zM16.5 9.5l5 5M21.5 9.5l-5 5", true), ("t:magnet", "M5 3v9a7 7 0 0 0 14 0V3h-4.5v9a2.5 2.5 0 0 1-5 0V3zM5 7h4.500M14.5 7H19", true),
    ("prev", "M16 4.5v15L6 12z", false), ("next", "M8 4.5v15L18 12z", false), ("export", "M12 15V3M7.5 7.5L12 3l4.5 4.500M4 14v6h16v-6", true),
    ("crescent", "M15 4.2a8.5 8.5 0 1 0 0 15.6a7.9 7.9 0 1 1 0-15.6zM17 8.4l1.1 2.3 2.5.3-1.8 1.7.5 2.5-2.3-1.2-2.3 1.2.5-2.5-1.8-1.7 2.5-.3z", false),
    ("down", "M12 3v12M7 10l5 5 5-5M4 20h16", true), ("loop", "M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3", true), ("files", "M2.5 4.5h7.2l2 2.8h9.8v12.2h-19z", false), ("play", "M7 4.5v15l12.5-7.5z", false), ("stop", "M6 6h12v12H6z", false), ("rec", "M12 5a7 7 0 1 0 0 14a7 7 0 1 0 0-14z", false), ("prev", "M16 5v14l-10-7z", false), ("next", "M8 5v14l10-7z", false),
    ("gear", "M12 8.6a3.4 3.4 0 1 0 0 6.8a3.4 3.4 0 1 0 0-6.8zM10.4 2.5h3.2l.5 2.6l1.9.8l2.2-1.5l2.3 2.3l-1.5 2.2l.8 1.9l2.6.5v3.2l-2.6.5l-.8 1.9l1.5 2.2l-2.3 2.3l-2.2-1.5l-1.9.8l-.5 2.6h-3.2l-.5-2.6l-1.9-.8l-2.2 1.5l-2.3-2.3l1.5-2.2l-.8-1.9l-2.6-.5v-3.2l2.6-.5l.8-1.9l-1.5-2.2l2.3-2.3l2.2 1.5l1.9-.8z", true),
    ("keyboard", "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M18 10h.01M8 14h8", true), ("metronome", "M9 3h6l3.5 17h-13zM12 16L18 6M7 16h10", true), ("playlist", "M3 5h10v3.5H3zM8 10.2h13v3.5H8zM3 15.5h9V19H3z", false),
    ("rack", "M3 4h4v3.6H3zM9 4h3v3.6H9zM13.5 4h3v3.6h-3zM18 4h3v3.6h-3zM3 10h4v3.6H3zM9 10h3v3.6H9zM13.5 10h3v3.6h-3zM18 10h3v3.6h-3zM3 16h4v3.6H3zM9 16h3v3.6H9zM13.5 16h3v3.6h-3zM18 16h3v3.6h-3z", false),
    ("roll", "M3 3h4v18H3zM9 5h6v3H9zM14 10h7v3h-7zM9 15h5v3H9z", false), ("faders", "M5 3v18M12 3v18M19 3v18M2.8 8h4.4M9.8 15h4.4M16.8 6h4.4", true), ("pads", "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z", false),
    ("trash", "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5", true), ("plus", "M12 5v14M5 12h14", true), ("max", "M5 5h14v14H5z", true), ("close", "M6 6l12 12M18 6L6 18", true), ("more", "M5 12h.01M12 12h.01M19 12h.01", true),
    // the pictures of songs without a cover
    ("lib:note", "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", true),
    ("lib:notes", "M10 17V4c3 1 7 3 7 8M10 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", true),
    ("lib:mic", "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3M8 22h8", true),
    ("lib:drum", "M4 8c0-2 3.6-3.5 8-3.5S20 6 20 8s-3.6 3.5-8 3.5S4 10 4 8zM4 8v8c0 2 3.6 3.5 8 3.5s8-1.5 8-3.5V8M15.5 2 12 8M8.5 2 12 8", true),
    ("lib:keys", "M3 4h18v16H3zM7.5 4v9h2V4M14.5 4v9h2V4M8.5 13v7M15.5 13v7M12 4v16", true),
    ("lib:wave", "M2 12h3l3-8 4 16 4-12 3 4h3", true),
    ("lib:headphones", "M3 18v-6a9 9 0 0 1 18 0v6M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z", true),
    ("lib:guitar", "M21 3l-8 8M19 1.5l3.5 3.5M12.5 10.5a3.5 3.5 0 0 0-4.6-.4 2.6 2.6 0 0 0-.8 2.3C4.3 12.6 2 14.5 2 17c0 2.8 2.2 5 5 5 2.5 0 4.4-2.3 4.6-5.1a2.6 2.6 0 0 0 2.3-.8 3.5 3.5 0 0 0-.4-4.6zM7.5 16.5h.01", true),
    ("lib:vinyl", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM12 12h.01", true),
    ("lib:bolt", "M13 2 4 14h7l-1 8 9-12h-7z", true),
    ("lib:fire", "M12 22c4 0 7-3 7-7 0-4.5-3-6.5-4-9.5-1 2-2 3-3 3 0-3-1-5.5-3-7.5 0 4.5-4 7-4 14 0 4 3 7 7 7z", true),
    ("lib:star", "M12 2.5l2.9 6.4 7 .7-5.2 4.7 1.5 6.9L12 17.6l-6.2 3.6 1.5-6.9L2.1 9.6l7-.7z", true),
    ("lib:heart", "M12 20.5s-7.5-4.6-9.3-9.2C1.4 8 3.4 4.5 7 4.5c2.1 0 3.6 1.2 5 3 1.4-1.8 2.9-3 5-3 3.6 0 5.6 3.5 4.3 6.8-1.8 4.6-9.3 9.2-9.3 9.2z", true),
    ("lib:moon", "M21 13A9 9 0 1 1 11 3a7 7 0 0 0 10 10z", true),
    ("lib:sun", "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4", true),
    ("lib:rocket", "M5 15c-1.5 1.3-2 5-2 5s3.7-.5 5-2c.7-.8.7-2.1-.1-2.9-.8-.8-2.1-.8-2.9-.1zM12 15l-3-3a22 22 0 0 1 2-4A13 13 0 0 1 22 2c0 2.7-.8 7.5-6 11a22 22 0 0 1-4 2zM9 12H4s.6-3 2-4c1.6-1.1 5 0 5 0M12 15v5s3-.6 4-2c1.1-1.6 0-5 0-5", true),
];
/// Draws an icon, sharp at any scale.
pub fn icon(p: &Painter, center: Pos2, size: f32, name: &str, c: Color32) {
    let ctx = p.ctx();
    let px = (size * ctx.pixels_per_point()).round().max(1.0) as u32;
    let id = ICONS.with_borrow_mut(|m| m.entry((name.to_string(), px)).or_insert_with(|| ctx.load_texture("icon", raster(name, px).unwrap_or_else(|| ColorImage::filled([1, 1], Color32::TRANSPARENT)), TextureOptions::LINEAR)).id());
    let ppp = ctx.pixels_per_point();
    let min = ((center - Vec2::splat(size / 2.0)) .to_vec2() * ppp).round() / ppp;
    p.image(id, Rect::from_min_size(min.to_pos2(), Vec2::splat(px as f32 / ppp)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), c);
}
/// A folder with an icon on it, as in the browser.
pub fn folder(p: &Painter, r: Rect, c: Color32, glyph: &str) {
    let tab = Rect::from_min_size(r.min, vec2(r.width() * 0.45, 6.0));
    p.rect_filled(tab, 2, mix(c, Color32::BLACK, 0.18));
    shade(p, Rect::from_min_max(r.min + vec2(0.0, 3.0), r.max), 3, mix(c, Color32::WHITE, 0.12), mix(c, Color32::BLACK, 0.12));
    icon(p, r.center() + vec2(0.0, 1.5), 10.0, glyph, Color32::from_white_alpha(235));
}
pub fn logo(p: &Painter, r: Rect) {
    let k = r.width() / 120.0;
    p.rect_filled(r, (28.0 * k) as u8, hex("#0E0F13"));
    for (x, y, h) in [(9.0, 20.0, 84.0), (31.0, 48.0, 56.0), (53.0, 68.0, 36.0), (75.0, 48.0, 56.0), (97.0, 20.0, 84.0)] {
        let s = k * 0.766;
        p.rect_filled(Rect::from_min_size(r.min + vec2(14.0 * k + x * s, 14.0 * k + y * s), vec2(14.0 * s, h * s)), (7.0 * s) as u8, hex("#F3F1EC"));
    }
    p.circle_filled(r.min + vec2(14.0 + 60.0 * 0.766, 14.0 + 46.0 * 0.766) * k, 9.0 * 0.766 * k, hex("#FF5A3C"));
}
/// The logo as pixels, for the window's icon.
pub fn logo_pixels(n: u32) -> Vec<u8> {
    use tiny_skia as sk;
    let mut pm = sk::Pixmap::new(n, n).expect("a size above zero");
    let k = n as f32 / 120.0;
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    let mut round = |x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 3]| {
        let mut b = sk::PathBuilder::new();
        let q = r * 0.5523;
        b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - r + q, y, x + w, y + r - q, x + w, y + r); b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - r + q, x + w - r + q, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h); b.cubic_to(x + r - q, y + h, x, y + h - r + q, x, y + h - r); b.line_to(x, y + r); b.cubic_to(x, y + r - q, x + r - q, y, x + r, y); b.close();
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        if let Some(p) = b.finish() { pm.fill_path(&p, &paint, sk::FillRule::Winding, sk::Transform::from_scale(k, k), None); }
    };
    round(0.0, 0.0, 120.0, 120.0, 28.0, [0x0E, 0x0F, 0x13]);
    let s = 0.766;
    for (x, y, h) in [(9.0, 20.0, 84.0), (31.0, 48.0, 56.0), (53.0, 68.0, 36.0), (75.0, 48.0, 56.0), (97.0, 20.0, 84.0)] { round(14.0 + x * s, 14.0 + y * s, 14.0 * s, h * s, 7.0 * s, [0xF3, 0xF1, 0xEC]); }
    round(14.0 + 51.0 * s, 14.0 + 37.0 * s, 18.0 * s, 18.0 * s, 9.0 * s, [0xFF, 0x5A, 0x3C]);
    pm.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()
}
