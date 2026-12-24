//! The channel rack: one row per instrument, with its steps.
use crate::app::{App, Ask, Drag};
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::model::*;

#[derive(Default)]
pub struct Rack { paint: Option<bool>, x: f32 }
const H: f32 = 30.0;
const LEFT: f32 = 250.0;

impl App {
    pub fn rack_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect) {
        let t = th();
        let s = self.song();
        let mut x = head.left();
        let w = 150f32.min(head.right() - x - 130.0);
        if w > 60.0 { self.pattern_pick(ui, Rect::from_min_size(pos2(x, head.top()), vec2(w, head.height())), "rackpat"); x += w + 6.0; }
        match self.head_btns(ui, &mut x, head, &[("+ bar", false), ("− bar", false)]) {
            Some(0) => self.edit(|d| { let n = d.pattern_beats(d.cur()) / d.sig; d.cur_mut().bars = Some(n + 1.0); }),
            Some(_) => self.edit(|d| {
                let bars = d.pattern_beats(d.cur()) / d.sig;
                if bars < 2.0 { return; }
                let end = (bars - 1.0) * d.sig;
                let p = d.cur_mut();
                p.bars = Some(bars - 1.0);
                for c in p.data.values_mut() { c.steps.truncate((end * 4.0) as usize); c.notes.retain(|n| n.s < end); for n in &mut c.notes { n.d = n.d.min(end - n.s); } }
            }),
            None => {}
        }
        let steps = (s.pattern_beats(s.cur()) * 4.0).round() as usize;
        let per = (s.sig * 4.0).max(1.0) as usize;
        const W: f32 = 20.6;
        let view = body.width() - LEFT - 46.0;
        let total = steps as f32 * W + (steps / 4) as f32 * 2.0;
        if ui.rect_contains_pointer(body) { let d = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.x)); self.rack.x -= d; }
        self.rack.x = self.rack.x.clamp(0.0, (total - view).max(0.0));
        let (down, right, ptr, ctrl) = ui.input(|i| (i.pointer.primary_down(), i.pointer.secondary_down(), i.pointer.latest_pos(), i.modifiers.command));
        if !down && !right { self.rack.paint = None; }
        let beat = if self.playing() && !s.song_mode() { Some((self.pos() * 4.0) as usize) } else { None };

        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(6.0, 5.0))));
        c.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            for (ci, c) in s.channels.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(body.width() - 14.0, H), Sense::hover());
                if !ui.is_rect_visible(r) { continue; }
                self.row(ui, &s, ci, c, r.shrink2(vec2(0.0, 1.5)));
                let area = Rect::from_min_max(pos2(r.left() + LEFT, r.top() + 2.0), pos2(r.right() - 26.0, r.bottom() - 2.0));
                let cell = s.cur().data.get(&c.id);
                let mut u = ui.new_child(UiBuilder::new().max_rect(area).id_salt(&c.id));
                u.set_clip_rect(area.intersect(ui.clip_rect()));
                let whole = u.interact(area, u.scope_id().with("cells"), Sense::click_and_drag());
                if c.kind == "audio" { put(u.painter(), pos2(area.left() + 4.0, area.center().y), Align2::LEFT_CENTER, "Sound in the playlist", ui_font(11.0), t.dim); continue; }
                if cell.is_some_and(|c| !c.notes.is_empty()) {
                    // a melody: a small picture of the piano roll
                    let p = u.painter();
                    sunken(p, area, 4);
                    let notes = &cell.unwrap().notes;
                    let (lo, hi) = (notes.iter().map(|n| n.p).min().unwrap_or(0), notes.iter().map(|n| n.p).max().unwrap_or(1));
                    let k = area.width().min(total) / (steps as f32 / 4.0);
                    let h = (area.height() - 8.0) / ((hi - lo) as f32 + 1.0).max(6.0);
                    for n in notes { let y = area.bottom() - 4.0 - (n.p - lo) as f32 * h; p.rect_filled(Rect::from_min_size(pos2(area.left() + n.s as f32 * k, y - h.max(2.0)), vec2((n.d as f32 * k - 1.0).max(1.5), h.max(2.0))), 1, hex(&c.color)); }
                    if whole.clicked() { self.ch = c.id.clone(); self.wins.open(&self.ctx.clone(), Win::Piano); }
                    continue;
                }
                if whole.hovered() { self.hint = "Click or drag to paint steps, right-click to erase, Ctrl+wheel sets how loud a step is".into(); }
                for i in 0..steps {
                    let x = area.left() + i as f32 * W + (i / 4) as f32 * 2.0 - self.rack.x;
                    if x + W < area.left() || x > area.right() { continue; }
                    let b = Rect::from_min_size(pos2(x + 1.0, area.top() + 1.0), vec2(W - 3.0, area.height() - 2.0));
                    let v = cell.and_then(|c| c.steps.get(i)).and_then(|s| s.vel());
                    let p = u.painter();
                    let alt = (i % per) / 4 % 2 == 1;
                    let (a, z) = match v { Some(_) => (t.step_on1, t.step_on2), None if alt => (t.step_alt1, t.step_alt2), None => (t.step1, t.step2) };
                    shade(p, b, 3, a, z);
                    p.rect_stroke(b, 3, Stroke::new(1.0, if beat == Some(i) { t.accent } else { t.line }), StrokeKind::Outside);
                    if let Some(v) = v { let h = 2.0 + (b.height() - 6.0) * (v / 127.0) * 0.35; p.rect_filled(Rect::from_min_max(pos2(b.left() + 3.0, b.bottom() - 2.0 - h), pos2(b.right() - 3.0, b.bottom() - 2.0)), 1, t.accent); }
                    let over = ptr.is_some_and(|q| b.expand2(vec2(1.5, 1.0)).contains(q)) && whole.contains_pointer();
                    if !over { continue; }
                    if ctrl && let Some(v) = v {
                        let d = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
                        if d != 0.0 { let id = c.id.clone(); let n = f64::from((v + d * 0.25).clamp(1.0, 127.0)); self.edit(|x| if let Some(c) = x.cur_mut().data.get_mut(&id) { c.steps[i] = Step::Vel(n); }); }
                        continue;
                    }
                    if (down || right) && whole.is_pointer_button_down_on() || self.rack.paint.is_some() {
                        let set = *self.rack.paint.get_or_insert(!right && v.is_none());
                        if v.is_some() != set {
                            let id = c.id.clone();
                            self.ch.clone_from(&id);
                            self.edit(|x| { let c = x.cur_mut().data.entry(id).or_default(); if c.steps.len() <= i { c.steps.resize(i + 1, Step::OFF); } c.steps[i] = Step::On(set); });
                            if set && !self.playing() { self.hit(ci, c.root); }
                        }
                    }
                }
            }
            let (r, _) = ui.allocate_exact_size(vec2(body.width() - 14.0, H), Sense::hover());
            let b = btn(ui, Rect::from_min_size(r.min + vec2(110.0, 4.0), vec2(132.0, 23.0)), "addch", "+ Add instrument", false);
            Popup::menu(&b).show(|ui| if let Some(k) = crate::top::inst_menu(ui, &self.plugins(true)) { self.add_inst(&k, ""); });
        });
        // dropped on the rack, not on a channel: a new one
        let drop = ui.interact(body, ui.scope_id().with("rackdrop"), Sense::hover());
        if let Some(d) = drop.dnd_release_payload::<Drag>() { match &*d { Drag::Sound(s) => self.add_sampler(s), Drag::Inst(k, p) => self.add_inst(k, p), _ => {} } }
    }

    /// Plays a channel once, to hear it.
    pub fn hit(&mut self, ci: usize, pitch: i32) {
        use musico_core::engine::Cmd;
        self.send(Cmd::On { ch: ci as u32, pitch, vel: 100.0 });
        self.send(Cmd::Off { ch: ci as u32, pitch });
    }

    fn row(&mut self, ui: &mut Ui, s: &Song, ci: usize, c: &Channel, r: Rect) {
        let t = th();
        let cur = c.id == self.ch;
        let p = ui.painter();
        shade(p, r, 5, mix(t.panel2, t.text, if cur { 0.05 } else { 0.0 }), t.panel);
        if cur { p.rect_stroke(r, 5, Stroke::new(1.0, alpha(t.accent, 0.7)), StrokeKind::Inside); }
        let cy = r.center().y;
        let id = c.id.clone();
        let l = led(ui, pos2(r.left() + 13.0, cy), 5.0, ("m", &id), !c.mute, hex("#7BE05A"), "On or off. Right-click: only this one");
        if l.clicked() { self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.mute ^= true; }); }
        if l.secondary_clicked() { self.edit(|d| { let alone = d.channels.iter().all(|c| c.mute == (c.id != id)); for c in &mut d.channels { c.mute = !alone && c.id != id; } }); }
        if let Some(v) = knob(ui, Rect::from_center_size(pos2(r.left() + 36.0, cy), Vec2::splat(20.0)), ("p", &id), f64::from(c.pan), &Range::new(-1.0, 1.0, 0.0).both(), "Pan", t.pulse) { self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.pan = v as f32; }); }
        if let Some(v) = knob(ui, Rect::from_center_size(pos2(r.left() + 62.0, cy), Vec2::splat(20.0)), ("v", &id), f64::from(c.vol), &Range::new(0.0, 1.25, 0.78), "Volume", t.accent) { self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.vol = v as f32; }); }
        // the mixer track: drag or wheel to change
        let ir = Rect::from_center_size(pos2(r.left() + 92.0, cy), vec2(28.0, 18.0));
        let x = ui.interact(ir, ui.scope_id().with(("ins", &id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        ui.painter().rect_filled(ir, 3, t.meter);
        let ins = c.insert.unwrap_or(0);
        put(ui.painter(), ir.center(), Align2::CENTER_CENTER, &if ins == 0 { "M".to_string() } else { ins.to_string() }, mono(10.0), t.lcd);
        let acc = x.id.with("a");
        let mut a: f32 = ui.data(|d| d.get_temp(acc)).unwrap_or(0.0);
        if x.dragged() { a -= x.drag_delta().y / 8.0; } else if x.hovered() { a += ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y)) / 40.0; }
        let k = a.trunc();
        ui.data_mut(|d| d.insert_temp(acc, a - k));
        if k != 0.0 { let n = (ins as i64 + k as i64).clamp(0, s.mixer.len() as i64 - 1) as usize; self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.insert = Some(n); }); }
        if x.clicked() { self.ins = ins; self.monitor(); self.wins.open(&self.ctx.clone(), Win::Mixer); }
        x.on_hover_text(format!("Mixer track: {}. Drag to change, click to show", s.mixer.get(ins).map_or("", |m| m.name.as_str())));

        let nr = Rect::from_min_max(pos2(r.left() + 111.0, r.top() + 2.0), pos2(r.left() + LEFT - 8.0, r.bottom() - 2.0));
        let n = ui.interact(nr, ui.scope_id().with(("name", &id)), Sense::click());
        raised(ui.painter(), nr, 4, n.hovered());
        ui.painter().rect_filled(Rect::from_min_size(nr.min, vec2(3.0, nr.height())), 1, hex(&c.color));
        put_in(ui.painter(), nr.shrink2(vec2(10.0, 0.0)), Align::Min, &c.name, ui_font(12.5), if c.mute { t.dim } else { t.text });
        if n.hovered() { self.hint = "Click opens the instrument, right-click shows more. Drop a sound here to replace it.".into(); }
        if n.clicked() { self.ch = id.clone(); self.wins.open(&self.ctx.clone(), Win::Inst(id.clone())); }
        if let Some(d) = n.dnd_release_payload::<Drag>() {
            match (*d).clone() {
                Drag::Sound(x) => self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.kind = "sampler".into(); c.synth = None; c.preset = None; c.params.clear(); c.name = crate::app::sound_name(&x); c.sample = Some(x); }),
                Drag::Inst(k, _) if k.starts_with("vst3:") => self.add_inst(&k, ""),
                Drag::Inst(k, p) if k != "sampler" => self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.kind = "synth".into(); c.synth = Some(k); c.name.clone_from(&p); c.preset = Some(p); c.params.clear(); }),
                Drag::Fx(k) => self.add_fx(ins, &k),
                _ => {}
            }
            // taken: the rack below must not add it again
            DragAndDrop::clear_payload(ui.ctx());
        }
        n.context_menu(|ui| self.channel_menu(ui, ci, c));
        meter(ui.painter(), Rect::from_center_size(pos2(r.right() - 12.0, cy), vec2(7.0, r.height() - 8.0)), self.ch_levels.get(ci).copied().unwrap_or(0.0));
    }

    fn channel_menu(&mut self, ui: &mut Ui, ci: usize, c: &Channel) {
        let id = c.id.clone();
        if ui.button("Piano roll").clicked() { self.ch = id.clone(); self.wins.open(&self.ctx.clone(), Win::Piano); }
        if ui.button("Rename…").clicked() { let i = id.clone(); self.ask = Some(Ask::Name("Rename the channel".into(), c.name.clone(), Box::new(move |a, s| a.edit(|d| if let Some(c) = d.channel_mut(&i) { c.name = s; })))); }
        ui.menu_button("Colour", |ui| for k in COLORS { let (r, x) = ui.allocate_exact_size(vec2(90.0, 18.0), Sense::click()); ui.painter().rect_filled(r, 4, hex(k)); if x.clicked() { self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.color = k.into(); }); ui.close(); } });
        if ui.button("Clone").clicked() { self.edit(|d| { let mut n = d.channels[ci].clone(); n.id = uid(); n.name += " (2)"; for p in &mut d.patterns { if let Some(x) = p.data.get(&d.channels[ci].id).cloned() { p.data.insert(n.id.clone(), x); } } d.channels.insert(ci + 1, n); }); }
        ui.separator();
        let fill = |a: &mut App, f: &dyn Fn(usize, usize, &[Step]) -> Step| { let id = id.clone(); a.edit(|d| { let n = (d.pattern_beats(d.cur()) * 4.0) as usize; let c = d.cur_mut().data.entry(id).or_default(); let mut old = c.steps.clone(); old.resize(n, Step::OFF); c.steps = (0..n).map(|i| f(i, n, &old)).collect(); }); };
        ui.menu_button("Fill", |ui| for k in [1usize, 2, 4, 8] { if ui.button(if k == 1 { "Every step".into() } else { format!("Every {k} steps") }).clicked() { fill(self, &|i, _, _| Step::On(i % k == 0)); } });
        if ui.button("Shift left").clicked() { fill(self, &|i, n, o| o[(i + 1) % n]); }
        if ui.button("Shift right").clicked() { fill(self, &|i, n, o| o[(i + n - 1) % n]); }
        if ui.button("Clear this pattern").clicked() { let id = c.id.clone(); self.edit(|d| { d.cur_mut().data.remove(&id); }); }
        ui.separator();
        if ci > 0 && ui.button("Move up").clicked() { self.edit(|d| d.channels.swap(ci, ci - 1)); }
        if ci + 1 < self.doc.song().channels.len() && ui.button("Move down").clicked() { self.edit(|d| d.channels.swap(ci, ci + 1)); }
        if ui.button("Delete").clicked() { let id = c.id.clone(); self.edit(|d| d.delete_channel(&id)); self.wins.close(&Win::Inst(id.clone())); if self.ch == id { self.ch = self.doc.song().channels.first().map(|c| c.id.clone()).unwrap_or_default(); } }
    }
}
