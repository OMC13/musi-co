//! The shortcuts, where to find and support Musi-Co, and the icons of the browser's folders.
use crate::app::App;
use crate::look::*;
use eframe::egui::*;
use musico_core::defs::defs;
use serde_json::json;
use std::path::Path;

pub const HOME: &str = "https://github.com/omarchereef/musi-co";
const LINKS: [(&str, &str, &str, &str, &str); 4] = [
    ("Buy me a coffee on Ba9chich", "Tip Omar on Ba9chich, the Tunisian creator support site. Every dinar keeps Musi-Co free.", "https://ba9chich.com/en/omarcherifx33", "#E70013", "heart"),
    ("Star Musi-Co on GitHub", "Stars help other musicians find the project. Report bugs and ideas there too.", HOME, "#24292F", "star"),
    ("Instagram · @omar_chereef", "Follow for updates, beats and behind the scenes.", "https://www.instagram.com/omar_chereef/", "#C13584", "heart"),
    ("TikTok · @omar_chereef", "Short videos about Musi-Co and the AI tools Omar builds.", "https://www.tiktok.com/@omar_chereef", "#111111", "note"),
];
const KEYS: [(&str, &[(&str, &str)]); 6] = [
    ("Windows", &[("F5 · F6 · F7 · F9", "Playlist, channel rack, piano roll, mixer"), ("F8", "Plugin library"), ("Alt+F8", "Browser"), ("Shift+F8", "Sound library"), ("Shift+F4", "Patterns"), ("F3", "Drum pad (its pads have keys of their own)"), ("Shift+F3 · Shift+F2", "Voice Live, looper"), ("Shift+F9", "AI Co-pilot: help with the mix"), ("F11", "AI Co-pilot"), ("F10 · F1", "Settings, shortcuts"), ("Esc", "Let go of what is selected, then close the window in front")]),
    ("Playing", &[("Space", "Play and stop"), ("L", "Pattern or song"), ("Z to M, Q to O", "Play notes (Ctrl+T turns it on and off)"), ("Alt+↑ ↓", "Octave of those keys"), ("1 to 5 · Q to T", "In the looper: record and play, stop (Shift: clear)"), ("A to F · Z to V", "In the looper: voice effects, loop effects")]),
    ("Song", &[("The logo · Ctrl+O", "Project library"), ("Ctrl+N", "New project"), ("Ctrl+S", "Save"), ("Ctrl+Shift+S · Ctrl+Shift+O", "Save or open a .musico file"), ("Ctrl+R · Ctrl+Shift+R", "Export window, master and export"), ("Ctrl+Z · Ctrl+Y", "Undo, redo")]),
    ("Patterns and channels", &[("F4 · F2", "New pattern, rename it"), ("+ · −", "Next and previous pattern"), ("Ctrl+click · Shift+click", "Select more channels"), ("Drag on empty space", "Select channels in a box"), ("Delete", "Delete the selected channels"), ("Alt+↑ ↓", "Move the channel, when the rack is in front")]),
    ("Notes and clips", &[("P · D · B · T", "Draw, delete, paint, mute (when the keys don't play notes)"), ("Right-click", "What can be done with it; drag to erase"), ("Ctrl+A · Ctrl+C · Ctrl+V · Delete", "Select all, copy, paste, delete"), ("Ctrl+B", "Repeat what is selected right after itself"), ("Ctrl+Q", "Quantize notes"), ("Arrow keys", "Move what is selected (Shift: an octave)"), ("Ctrl+drag", "Select in a box"), ("Shift+drag", "Copy while moving"), ("Alt while dragging", "Ignore the grid"), ("Ctrl+wheel · Shift+wheel", "Zoom, scroll sideways")]),
    ("Knobs", &[("Shift while turning", "Finer"), ("Double-click", "Back to its usual value"), ("Right-click", "Type a value")]),
];
const COLOURS: [&str; 16] = ["#FF5A3C", "#FF8A3D", "#E8B04B", "#F2D94E", "#9BD04A", "#4CC38A", "#2FD3B5", "#4FC3F7", "#5B8CFF", "#8C9BFF", "#C98BFF", "#F27BB0", "#FF3CAC", "#E70013", "#A0A4AE", "#6B5B4B"];

fn page(ui: &mut Ui, body: Rect, f: impl FnOnce(&mut Ui)) {
    let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(16.0, 12.0))));
    ScrollArea::vertical().auto_shrink(false).show(&mut c, f);
}
fn hero(ui: &mut Ui, title: &str, about: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        logo(ui.painter(), r);
        ui.add_space(6.0);
        ui.vertical(|ui| { ui.label(RichText::new(title).font(head(17.0))); ui.label(RichText::new(about).size(12.5).color(th().muted)); });
    });
    ui.add_space(10.0);
}

impl App {
    pub fn keys_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        page(ui, body, |ui| for (g, list) in KEYS {
            ui.label(RichText::new(g).font(bold(12.5)).color(t.muted));
            for (k, s) in list {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 21.0), Sense::hover());
                put(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, k, bold(12.0), t.accent2);
                put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 205.0, r.top()), r.max), Align::Min, s, ui_font(12.5), t.text);
            }
            ui.add_space(8.0);
        });
    }
    pub fn support_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        page(ui, body, |ui| {
            hero(ui, "Musi-Co is free and open source", "Made by Omar Cherif in Tunisia. If Musi-Co helps your music, you can support its development:");
            for (name, about, url, c, g) in LINKS {
                let (r, x) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 62.0), Sense::click());
                raised(ui.painter(), r, 9, x.hovered());
                let b = Rect::from_center_size(pos2(r.left() + 33.0, r.center().y), Vec2::splat(38.0));
                ui.painter().rect_filled(b, 9, hex(c));
                icon(ui.painter(), b.center(), 21.0, g, Color32::WHITE);
                put(ui.painter(), pos2(r.left() + 64.0, r.top() + 20.0), Align2::LEFT_CENTER, name, bold(13.5), t.text);
                put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 64.0, r.top() + 32.0), r.max - vec2(10.0, 8.0)), Align::Min, about, ui_font(11.5), t.muted);
                if x.on_hover_text(url).clicked() { ui.ctx().open_url(OpenUrl::new_tab(url)); }
                ui.add_space(3.0);
            }
            ui.label(RichText::new("Thank you ♥").color(t.muted));
        });
    }
    pub fn about_ui(&mut self, ui: &mut Ui, body: Rect) {
        page(ui, body, |ui| {
            hero(ui, "Musi-Co", &format!("Version {} · made by Omar Cherif in Tunisia", musico_core::VERSION));
            for s in ["A free music studio: patterns, a piano roll, a playlist, a mixer, instruments, effects, VST3 plugins, recording, a looper and live voice effects.", "The whole program is written in Rust. There is no web browser inside it.",
                "Free software under the GNU General Public License, version 3 or later. You may use it for any music, also to earn money with it.", "The recorded instruments and the sounds of Freesound have licences of their own; the sound library shows them beside each sound.", "The note check of Voice Live is SwiftF0 by Lars Nieradzik, under the MIT licence."] { ui.label(s); ui.add_space(6.0); }
            ui.horizontal(|ui| {
                if ui.button("Musi-Co on GitHub").clicked() { ui.ctx().open_url(OpenUrl::new_tab(HOME)); }
                if ui.button("Report a problem").clicked() { ui.ctx().open_url(OpenUrl::new_tab(format!("{HOME}/issues"))); }
                if ui.button("Musi-Co's folder").clicked() { let d = self.dirs.own.clone(); self.show_folder(&d); }
            });
        });
    }
    /// Opens a folder in the computer's own file window.
    pub fn show_folder(&mut self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Err(e) = std::process::Command::new(if cfg!(windows) { "explorer.exe" } else { "xdg-open" }).arg(dir).spawn() { self.fail(format!("{} could not be opened ({e}).", dir.display())); }
    }

    // ---- the icons of the browser ----
    /// The symbol and colour of a folder of the browser: the one chosen, or its own.
    pub fn folder_look(&self, key: &str, g: &str, c: Color32) -> (String, Color32) {
        let v = self.set.v.get("icons").and_then(|v| v.get(key));
        let s = |k: &str| v.and_then(|v| v[k].as_str());
        (s("g").unwrap_or(g).into(), s("c").map_or(c, hex))
    }
    pub fn set_folder_look(&mut self, key: &str, look: Option<(&str, Color32)>) {
        let mut v = self.set.v.get("icons").cloned().filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
        if let Some(o) = v.as_object_mut() { match look { Some((g, c)) => { o.insert(key.into(), json!({"g": g, "c": format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())})); } None => { o.remove(key); } } }
        self.set.set("icons", v);
    }
    pub fn reset_icons(&mut self) { self.set.set("icons", json!({})); self.say("Icons reset"); }
    pub fn icons_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let all = self.browser_folders();
        let i = all.iter().position(|f| f.0 == self.browser.icon_of).unwrap_or(0);
        let Some((key, name, g, c)) = all.get(i).cloned() else { return };
        page(ui, body, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Folder").color(t.muted));
                ComboBox::from_id_salt("folder").selected_text(&name).width(230.0).height(360.0).show_ui(ui, |ui| for f in &all { if ui.selectable_label(f.0 == key, &f.1).clicked() { self.browser.icon_of = f.0.clone(); } });
                if ui.button("Reset").clicked() { self.set_folder_look(&key, None); }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(54.0, 40.0), Sense::hover()); folder(ui.painter(), r, c, &g); ui.label(RichText::new(&name).font(head(15.0))); });
            ui.add_space(8.0);
            ui.label(RichText::new("Colour").font(bold(12.0)));
            ui.horizontal_wrapped(|ui| {
                for x in COLOURS {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    ui.painter().rect_filled(r.shrink(2.0), 5, hex(x));
                    if hex(x) == c || resp.hovered() { ui.painter().rect_stroke(r, 6, Stroke::new(1.6, t.text), StrokeKind::Inside); }
                    if resp.clicked() { self.set_folder_look(&key, Some((&g, hex(x)))); }
                }
                let mut own = c;
                if ui.color_edit_button_srgba(&mut own).on_hover_text("Another colour").changed() { self.set_folder_look(&key, Some((&g, own.to_opaque()))); }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Symbol").font(bold(12.0)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let mut names: Vec<&String> = defs().glyphs.keys().collect();
                names.sort();
                for x in names {
                    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 40.0), Sense::click());
                    if resp.hovered() || *x == g { ui.painter().rect_filled(r, 7, t.panel3); }
                    if *x == g { ui.painter().rect_stroke(r, 7, Stroke::new(1.5, c), StrokeKind::Inside); }
                    folder(ui.painter(), r.shrink2(vec2(8.0, 8.0)), c, x);
                    if resp.on_hover_text(x).clicked() { self.set_folder_look(&key, Some((x, c))); }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Right-click any folder in the browser to change its icon.").size(11.5).color(t.muted));
        });
    }
}
