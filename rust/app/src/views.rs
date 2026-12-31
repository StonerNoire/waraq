//! Everything on screen, drawn from the app's state.
use crate::{app::*, doc::{pos, Mark, Pos}, gfx::*, icons::Icon, letters::{self, UI, UI_BOLD}, pages::GAP, paper::{self, Tone}, ui::*};
use waraq_core::{flow, linter::Severity, paginator::eighths_label, standard::{self, LINE}, text::DayPart, Digits, Kind, TitlePage};

type U<'a> = Ui<'a, Act>;
const ALPHA_ON: f32 = 0.12;

impl App {
    /// Draws the window into `px`, `scale` pixels to each unit.
    pub fn draw(&mut self, px: &mut [u32], w: usize, h: usize, scale: f32, gear: &mut Gear, only: Option<Rect>) {
        let mut c = Canvas::new(px, w, h, scale); if let Some(r) = only { c.clip(r); }
        let (en, mouse, t) = (self.en(), if self.dialog.is_some() { (-1., -1.) } else { self.mouse }, self.theme());
        self.size = c.size(); self.boxes.clear(); let old: Vec<Rect> = self.scroll.iter().map(|s| s.area).collect(); for s in &mut self.scroll { s.area = Rect::default() }
        self.pages.update(&mut self.doc, &mut gear.letters);
        let u = &mut Ui { c, l: &mut gear.letters, shelf: &mut gear.shelf, t, en, mouse, hits: vec![] };
        let all = self.size; u.c.fill(all, t.panel); let mut r = all;
        // While something floats above, what is under it does not light up.
        let float = self.popup.is_some(); if float { u.mouse = (-1., -1.) }
        if self.mode == Mode::Welcome { self.welcome(u, r) } else {
            let calm = self.focus && self.mode == Mode::Write;
            if !calm {
                let top = r.top(30.); self.menu_bar(u, top); let bar = r.top(57.); self.toolbar(u, bar);
                if self.prefs.borrow().view.timeline && self.mode != Mode::Title { let a = r.top(50.); self.timeline(u, a) }
                let line = u.t.line; if self.prefs.borrow().view.nav { let a = u.part(r, 0., 250.); u.c.fill(u.part(a, 249., 1.), line); self.navigator(u, u.part(a, 0., 249.)); r = u.part(r, 250., r.w - 250.) }
                if self.panel != Panel::None && self.mode != Mode::Title { let a = u.part(r, r.w - 290., 290.); u.c.fill(u.part(a, 0., 1.), line); self.side(u, u.part(a, 1., 289.)); r = u.part(r, 0., r.w - 290.) }
            }
            match self.mode {
                Mode::Write => {
                    if self.finding { let a = r.top(45.); self.finder(u, a) } if !calm { let a = r.foot(40.); self.bar(u, a) }
                    if self.split && !calm { let half = (r.w / 2.).round(); let b = u.part(r, half, r.w - half); r = u.part(r, 0., half); self.write(u, r); self.pane(u, b) } else { self.write(u, r) }
                }
                Mode::Cards => self.cards(u, r), Mode::Title => self.title_view(u, r), Mode::Welcome => {}
            }
        }
        if float { u.mouse = mouse; self.popup_view(u) }
        if self.dropping { let c = u.t.ink; u.c.outline(all, 0., 3., c) }
        if let Some((at, t, r)) = self.tip.clone() { if self.now >= at && self.popup.is_none() && self.drag == Drag::None { self.tooltip(u, &t, r) } }
        if self.dialog.is_some() { u.mouse = self.mouse; self.dialog_view(u) }
        let hits = std::mem::take(&mut u.hits);
        // A partial redraw sees only a corner of the window, so what it learned is not kept.
        if only.is_none() { self.hits = hits } else { for (s, a) in self.scroll.iter_mut().zip(old) { s.area = a } }
    }

    // MARK: pieces

    /// Starts an area that scrolls. Give the height of what is in it to `scrolled` afterwards.
    fn scroller(&mut self, u: &mut U, z: Zone, area: Rect) -> (f32, [i32; 4]) { self.scroll[z as usize].area = area; (area.y - self.scroll[z as usize].at, u.c.clip(area)) }
    fn scrolled(&mut self, u: &mut U, z: Zone, height: f32, clip: [i32; 4]) {
        let s = &mut self.scroll[z as usize]; let was = (s.at, s.to); s.max = (height - s.area.h).max(0.); s.to = s.to.clamp(0., s.max); s.at = s.at.clamp(0., s.max); if was != (s.at, s.to) { self.redraw = true }
        if s.max > 0. {
            let s = *s; let t = thumb(&s); let track = rect(s.area.right() - 14., s.area.y, 14., s.area.h); let on = u.spot(track, Act::Thumb(z), Cursor::Arrow, None) || matches!(self.drag, Drag::Thumb(q, _) if q == z);
            let c = u.t.muted; let t = if on { rect(t.x, t.y, 8., t.h) } else { rect(t.x + 3., t.y, 5., t.h) }; u.c.round_tint(t, 4., c, if on { 0.75 } else { 0.4 });
        }
        u.c.unclip(clip);
    }
    fn heading(&self, u: &mut U, r: Rect, t: &str, n: usize) { let (a, b) = (u.t.text, u.t.muted); u.text(r, t, UI_BOLD, 14., a, Side::Start); let n = self.num(n); u.text(r, &n, UI, 12., b, Side::End); }
    fn field_box(&mut self, u: &mut U, r: Rect, id: Id, hint: &str, multi: bool, framed: bool, size: f32) {
        let on = self.field.as_ref().is_some_and(|f| f.0 == id); let inner = if framed { r.inset(9., if multi { 6. } else { 0. }) } else { r };
        if framed { let (f, l) = (u.t.field, if on { u.t.ink } else { u.t.line }); u.c.round(r, 5., f); u.c.outline(r, 5., if on { 1.5 } else { 1. }, l) }
        u.spot(r, Act::Field(id.clone()), Cursor::Text, None); self.boxes.push((id.clone(), inner, multi, size));
        let text = if on { self.field.as_ref().unwrap().1.text.clone() } else { self.field_text(&id) }; let clip = u.c.clip(if framed { r.inset(4., 1.) } else { rect(r.x - 2., r.y, r.w + 4., r.h) });
        if text.is_empty() && !hint.is_empty() { let c = u.t.muted; if multi { u.para(inner, hint, UI, size, c, size * 1.7, 3); } else { u.text(inner, hint, UI, size, c, Side::Start); } }
        let b = Box::new(u.l, inner, &text, multi, u.en, size); let (c, ink) = (u.t.text, u.t.ink);
        // The caret is always in view: long lines slide sideways, tall ones up.
        let (mut dx, mut dy) = (0., 0.); let mut caret = None;
        if let (true, Some((_, f))) = (on, &mut self.field) {
            let (x, row) = b.caret(u.l, &f.text, f.caret); let y = row as f32 * b.gap;
            if multi { f.scroll = f.scroll.min(y).max(y + b.gap - inner.h).max(0.); dy = f.scroll } else { let lo = x - inner.right() + 2.; let hi = x - inner.x; f.scroll = f.scroll.max(lo).min(hi); if lo <= 0. && hi >= 0. && b.lines.len() == 1 && f.scroll.abs() < 1. { f.scroll = 0. } dx = f.scroll }
            caret = Some((x - dx, b.inner.y + y - dy));
        }
        let picked = if on { self.field.as_ref().unwrap().1.range() } else { 0..0 };
        for (i, r) in b.lines.iter().enumerate() {
            let y = b.inner.y + i as f32 * b.gap - dy; if y > inner.bottom() { break } let l = u.l.plain(&text[r.clone()], UI, size, b.rtl); let x = if b.rtl { inner.right() - l.width } else { inner.x } - dx;
            let (a, z) = (picked.start.max(r.start), picked.end.min(r.end)); if a < z { for (q, w) in covered(&l, a - r.start..z - r.start) { u.inked(rect(x + q, y + 2., w, b.gap - 4.), 2., 0.24) } }
            let base = y + u.l.baseline(UI, size, b.gap); u.l.draw(&mut u.c, &l, x, base, 1., size, c, 1.);
        }
        if let (Some((x, y)), true) = (caret, self.blink && self.active) { u.c.fill(rect(x - 0.75, y + 2., 1.5, b.gap - 4.), ink) }
        u.c.unclip(clip);
    }
    fn tooltip(&mut self, u: &mut U, t: &str, near: Rect) {
        let w = u.width(t, UI, 11.5) + 16.; let h = 24.; let y = if near.bottom() + 6. + h > self.size.h { near.y - h - 6. } else { near.bottom() + 6. }; let r = rect((near.cx() - w / 2.).clamp(4., (self.size.w - w - 4.).max(4.)), y, w, h);
        let (a, b) = (u.t.text, u.t.page); u.c.shadow(r, 2., 8., 0.2); u.c.round(r, 5., mix(a, b, 0.92)); u.text(r, t, UI, 11.5, b, Side::Middle);
    }

    // MARK: menus

    fn menu_bar(&mut self, u: &mut U, r: Rect) {
        let mut x = 8.; let open = self.popup.as_ref().and_then(|p| match p.which { Which::Top(i) => Some(i), _ => None });
        for (i, (t, _)) in self.menus().into_iter().enumerate() { let w = u.width(&t, UI, 12.5) + 18.; let b = u.part(r, x, w).inset(0., 3.); let h = u.hit(b, Act::Top(i)); if open == Some(i) { u.inked(b, 5., 0.16) } else if h { u.wash(b, 5., 0.07) } let c = u.t.text; u.text(b, &t, UI, 12.5, c, Side::Middle); x += w }
        // The script's name, with a dot while something is unsaved.
        let n = self.display_name(); let n = if self.dirty { format!("{n}  •") } else { n }; let c = u.t.muted; u.text(u.part(r, x + 20., (r.w - 2. * x - 40.).max(0.)), &n, UI, 12., c, Side::Middle);
    }
    fn popup_view(&mut self, u: &mut U) {
        let Some(p) = self.popup.take() else { return }; let all = self.size;
        let size = |u: &mut U, items: &[Item]| { let w = items.iter().map(|i| u.width(&i.label, UI, 13.) + if i.key.is_empty() { 0. } else { u.width(i.key, UI, 11.) + 28. }).fold(150., f32::max) + 58.; (w, items.iter().map(|i| 28. + if i.ruled { 9. } else { 0. }).sum::<f32>() + 10.) };
        let (w, h) = size(u, &p.items); let w = w.max(p.anchor.w); let x = if u.en { p.anchor.x } else { p.anchor.right() - w }; let x = x.clamp(4., (all.w - w - 4.).max(4.));
        let h = h.min(all.h - 8.); let y = if p.anchor.bottom() + 3. + h > all.h { (all.h - h - 4.).max(4.) } else { p.anchor.bottom() + 3. }; let r = rect(x, y, w, h);
        let list = |u: &mut U, r: Rect, items: &[Item], at: Option<usize>, act: &dyn Fn(usize) -> Act| -> Vec<Rect> {
            u.sheet(r); u.hit(r, Act::Nothing); let mut y = r.y + 5.; let mut o = vec![];
            for (i, it) in items.iter().enumerate() {
                if it.ruled { let c = u.t.line; u.c.fill(rect(r.x + 10., y + 4., r.w - 20., 1.), c); y += 9. }
                let b = rect(r.x + 5., y, r.w - 10., 28.); let h = u.hit(b, act(i)); if h || at == Some(i) { u.inked(b, 5., 0.16) } let (c, m, ink) = (u.t.text, u.t.muted, u.t.ink);
                if it.on { let x = u.at(b, 5., 14.) + 7.; u.icon(Icon::Check, x, b.cy(), 14., ink) }
                u.text(u.part(b, 26., b.w - 36.), &it.label, UI, 13., c, Side::Start); if !it.key.is_empty() { u.text(u.part(b, 26., b.w - 36.), it.key, UI, 11., m, Side::End); }
                if !it.sub.is_empty() { let x = u.at(b, b.w - 20., 14.) + 7.; u.arrow(Icon::After, x, b.cy(), 14., m) } o.push(b); y += 28.;
            } o
        };
        let rows = list(u, r, &p.items, p.at, &Act::Item);
        if let Some(s) = p.sub { let it = &p.items[s].sub; let (w, h) = size(u, it); let a = rows[s]; let x = if u.en { if r.right() + w > all.w { r.x - w } else { r.right() - 2. } } else if r.x - w < 0. { r.right() } else { r.x - w + 2. }; list(u, rect(x, (a.y - 5.).min(all.h - h - 4.), w, h), it, p.sub_at, &Act::Sub); }
        self.popup = Some(p);
    }
    fn dialog_view(&mut self, u: &mut U) {
        let all = self.size; u.c.tint(all, 0, 0.35); u.hit(all, Act::Nothing); let Some(d) = &self.dialog else { return };
        let w = 430f32.min(all.w - 40.); let n = u.l.wrap(&d.detail, &[(0..d.detail.len(), UI)], 13., w - 48., !u.en).len().min(6) as f32; let h = 112. + n * 22.; let r = rect((all.w - w) / 2., (all.h - h) * 0.4, w, h); u.sheet(r);
        let (c, m) = (u.t.text, u.t.muted); let i = r.inset(24., 0.); u.text(rect(i.x, r.y + 18., i.w, 26.), &d.title, UI_BOLD, 15., c, Side::Start); u.para(rect(i.x, r.y + 48., i.w, n * 22.), &d.detail, UI, 13., m, 22., 6);
        let mut x = i.w; let y = r.bottom() - 46.;
        for (n, (t, _)) in d.buttons.iter().enumerate() { let w = u.width(t, UI, 13.).max(44.) + 34.; x -= w; let b = u.part(rect(i.x, y, i.w, 30.), x, w); if n == 0 { u.primary(b, t, Act::Answer(n)) } else { u.button(b, t, Act::Answer(n)) } x -= 8. }
    }

    // MARK: toolbar

    fn toolbar(&mut self, u: &mut U, r: Rect) {
        let c = u.t.line; u.c.fill(rect(r.x, r.bottom() - 1., r.w, 1.), c); let a = r.inset(10., 5.); let names = r.w >= 1230.; let writing = self.mode == Mode::Write; let v = self.prefs.borrow().view.clone();
        let tip = |t: &str, k: &str| Some(if k.is_empty() { t.to_string() } else { format!("{t}  ({k})") });
        let tool = |s: &App, u: &mut U, x: f32, i: Icon, ar: &str, en: &str, key: &str, cmd: Cmd, on: bool| -> f32 {
            let t = s.l(ar, en); let w = if names { (u.width(t, UI, 11.) + 14.).max(50.) } else { 36. }; let b = u.part(a, x, w); let h = u.spot(b, Act::Cmd(cmd), Cursor::Arrow, tip(t, key)); if on { u.inked(b, 6., ALPHA_ON) } else if h { u.wash(b, 6., 0.07) }
            let (c, m) = if on { (u.t.ink, u.t.ink) } else { (u.t.text, u.t.muted) }; if names { u.icon(i, b.cx(), b.y + 14., 18., c); u.text(rect(b.x, b.y + 26., b.w, 18.), t, UI, 11., m, Side::Middle); } else { u.icon(i, b.cx(), b.cy(), 18., c) } x + w + 2.
        };
        // Small buttons that belong together, over one name.
        type Small<'a> = (Icon, &'a str, &'a str, &'a str, Cmd, bool, bool);
        let group = |s: &App, u: &mut U, x: f32, ar: &str, en: &str, parts: &[Small]| -> f32 {
            let w = parts.len() as f32 * 29. - 1.; let t = s.l(ar, en); let full = if names { w.max(u.width(t, UI, 11.)) } else { w }; let y = if names { a.y + 4. } else { a.cy() - 11. };
            for (i, &(icon, ar, en, key, cmd, on, live)) in parts.iter().enumerate() {
                let b = u.part(rect(a.x, y, a.w, 22.), x + (full - w) / 2. + i as f32 * 29., 28.); let h = live && u.spot(b, Act::Cmd(cmd), Cursor::Arrow, tip(s.l(ar, en), key)); if on { u.inked(b, 4., 0.14) } else if h { u.wash(b, 4., 0.08) }
                let c = if on { u.t.ink } else if live { u.t.text } else { mix(u.t.text, u.t.panel, 0.35) }; if matches!(icon, Icon::Undo | Icon::Redo | Icon::Before | Icon::After) { u.arrow(icon, b.cx(), b.cy(), 17., c) } else { u.icon(icon, b.cx(), b.cy(), 17., c) }
            }
            if names { let m = u.t.muted; u.text(u.part(rect(a.x, a.y + 26., a.w, 18.), x, full), t, UI, 11., m, Side::Middle); } x + full + 12.
        };
        let d = &self.doc; let takes = writing && (d.kind().takes_emphasis() || !d.is_empty()); let typing = self.field.is_some();
        let mut x = tool(self, u, 0., Icon::Nav, "المشاهد", "Scenes", "Ctrl+L", Cmd::Nav, v.nav) + 8.;
        // A tiling desktop can make the window narrower than its own limit; keys and menus still do all of this.
        if r.w >= 670. { x = group(self, u, x, "تراجع وإعادة", "Undo, Redo", &[(Icon::Undo, "تراجع", "Undo", "Ctrl+Z", Cmd::Undo, false, typing || d.can_undo()), (Icon::Redo, "إعادة", "Redo", "Ctrl+Y", Cmd::Redo, false, typing || d.can_redo())]); }
        let on = |m| takes && d.marked(m);
        if r.w >= 780. { x = group(self, u, x, "النمط", "Styles", &[(Icon::Bold, "عريض", "Bold", "Ctrl+B", Cmd::Mark(Mark::Bold), on(Mark::Bold), takes), (Icon::Underline, "تحته خط", "Underline", "Ctrl+U", Cmd::Mark(Mark::Underline), on(Mark::Underline), takes), (Icon::Strike, "يتوسطه خط", "Strikethrough", "Ctrl+Shift+X", Cmd::Mark(Mark::Strike), on(Mark::Strike), takes)]); }
        // The element of the current line.
        { let b = u.part(rect(a.x, if names { a.y + 3. } else { a.cy() - 12. }, a.w, 24.), x, 128.); let k = d.kind(); let h = writing && u.hit(b, Act::Cmd(Cmd::KindMenu)); let (f, l) = (u.t.field, if h { u.t.ink } else { u.t.line }); u.c.round(b, 5., f); u.c.outline(b, 5., 1., l);
          let c = if writing { u.t.text } else { u.t.muted }; let m = u.t.muted; u.text(u.part(b, 9., 100.), self.l(k.arabic(), k.english()), UI, 12.5, c, Side::Start); let cx = u.at(b, b.w - 21., 14.) + 7.; u.icon(Icon::Down, cx, b.cy(), 13., m);
          if names { u.text(u.part(rect(a.x, a.y + 26., a.w, 18.), x, 128.), self.l("العنصر", "Element"), UI, 11., m, Side::Middle); } x += 140.; }
        let marked = writing && d.blocks[d.index()].bookmark; let some = d.blocks.iter().any(|b| b.bookmark);
        // The narrowest windows leave out bookmarks, which also have keys and a menu.
        if r.w >= 890. { x = group(self, u, x, "العلامات", "Bookmarks", &[(Icon::Before, "العلامة السابقة", "Previous bookmark", "Shift+F2", Cmd::Bookmark(-1), false, some), (Icon::Bookmark, "ضع علامة أو أزلها", "Add or remove bookmark", "Ctrl+F2", Cmd::Bookmark(0), marked, writing), (Icon::After, "العلامة التالية", "Next bookmark", "F2", Cmd::Bookmark(1), false, some)]); }

        let right: [(Icon, &str, &str, &str, Cmd, bool); 7] = [(Icon::Split, "تقسيم", "Split", "Ctrl+\\", Cmd::Split, self.split), (Icon::Show, "إظهار", "Show", "", Cmd::ShowMenu, false), (Icon::Typewriter, "آلة كاتبة", "Typewriter", "Ctrl+Alt+T", Cmd::Typewriter, self.typewriter), (Icon::Checker, "المدقق", "Checker", "Ctrl+K", Cmd::Checker, self.panel == Panel::Checker), (Icon::Stats, "إحصاءات", "Statistics", "Ctrl+Alt+U", Cmd::Stats, self.panel == Panel::Stats), (Icon::Focus, "تركيز", "Focus", "Ctrl+Shift+D", Cmd::Focus, self.focus), (Icon::Share, "PDF", "PDF", "Ctrl+E", Cmd::Export(Format::Pdf), false)];
        let wide: f32 = right.iter().map(|t| if names { (u.width(self.l(t.1, t.2), UI, 11.) + 14.).max(50.) } else { 36. } + 2.).sum(); let mut q = a.w - wide; let end = q;
        for (i, ar, en, key, cmd, on) in right { q = tool(self, u, q, i, ar, en, key, cmd, on) }

        let modes = [(Icon::Title, "العنوان", "Title", Mode::Title), (Icon::Write, "الكتابة", "Write", Mode::Write), (Icon::Cards, "البطاقات", "Cards", Mode::Cards)]; let words = names || end - x > 300.;
        let ws: Vec<f32> = modes.iter().map(|m| if words { u.width(self.l(m.1, m.2), UI, 13.) + 49. } else { 40. }).collect(); let total: f32 = ws.iter().sum::<f32>() + 4.;
        let mut s = ((a.w - total) / 2.).clamp(x, (end - total - 8.).max(x)); let b = u.part(rect(a.x, a.cy() - 16., a.w, 32.), s, total); u.wash(b, 8., 0.09); s += 2.;
        for ((icon, ar, en, m), w) in modes.into_iter().zip(ws) {
            let b = u.part(rect(a.x, a.cy() - 14., a.w, 28.), s, w); let t = self.l(ar, en); let on = self.mode == m; let h = u.spot(b, Act::Cmd(Cmd::Mode(m)), Cursor::Arrow, (!words).then(|| t.to_string())); if on { let c = u.t.raised; u.c.shadow(b, 1., 3., 0.18); u.c.round(b, 6., c) } else if h { u.wash(b, 6., 0.05) }
            let c = if on { u.t.ink } else { u.t.text }; if words { let x = u.at(b, 14., 14.) + 7.; u.icon(icon, x, b.cy(), 15., c); u.text(u.part(b, 35., w - 45.), t, UI, 13., c, Side::Start); } else { u.icon(icon, b.cx(), b.cy(), 16., c) } s += w;
        }
    }

    // MARK: timeline and scenes

    fn timeline(&mut self, u: &mut U, r: Rect) {
        let line = u.t.line; u.c.fill(rect(r.x, r.bottom() - 1., r.w, 1.), line); let a = r.inset(12., 0.); let n = self.pages.pages.len().max(1); let at = |p: f64| (p / n as f64) as f32 * a.w; let here = self.scene();
        let step = [1, 2, 5, 10, 20, 50].into_iter().find(|s| *s as f32 * a.w / n as f32 >= 34.).unwrap_or(100); let m = u.t.muted;
        for i in 0..n { let big = i % step == 0; if !big && n >= 200 { continue } let x = u.at(a, at(i as f64), 1.); u.c.tint(rect(x, a.y, 1., if big { 6. } else { 3. }), m, if big { 1. } else { 0.4 }); if big { let t = self.num(i + 1); u.text(u.part(rect(a.x, a.y + 2., a.w, 13.), at(i as f64) + 5., 30.), &t, UI, 9.5, m, Side::Start); } }
        for i in 0..self.pages.scenes.len() {
            let s = &self.pages.scenes[i]; let w = (at(s.span.length) - 1.5).max(2.); let b = u.part(rect(a.x, a.y + 19., a.w, 25.), at(s.span.start), w); let (part, name, tip, block) = (s.part, if s.location.is_empty() { s.text.clone() } else { s.location.clone() }, s.text.clone(), s.block);
            let h = u.spot(b, Act::Scene(i), Cursor::Arrow, Some(tip)); let k = self.color(block); let c = if k == 0 { u.t.ink } else { u.t.colors[k] }; let on = here == Some(i);
            u.c.round_tint(b, 4., c, if h { 0.48 } else if on { 0.32 } else { match part { DayPart::Night => 0.38, DayPart::Edge => 0.27, _ => 0.17 } }); if on { u.c.outline(b, 4., 1.5, c) }
            if w > 22. { let t = u.t.text; u.text(b.inset(6., 0.), &name, UI, 11., t, Side::Start); }
        }
        let x = u.at(a, at(self.pages.progress(self.doc.index())), 2.); let c = u.t.ink; u.c.fill(rect(x, a.y + 4., 2., a.h - 6.), c); u.c.round(rect(x - 3., a.y + 1., 8., 8.), 4., c);
    }
    fn color(&self, block: usize) -> usize { self.doc.blocks.get(block).and_then(|b| b.meta.as_ref()).map_or(0, |m| m.color.clamp(0, 5) as usize) }
    fn part_icon(p: DayPart) -> Icon { match p { DayPart::Day => Icon::Day, DayPart::Night => Icon::Night, DayPart::Edge => Icon::Edge, DayPart::Unknown => Icon::Unknown } }
    fn navigator(&mut self, u: &mut U, mut r: Rect) {
        let (c, m, ink) = (u.t.text, u.t.muted, u.t.ink); let on = self.mode == Mode::Title;
        { let b = rect(r.x + 8., r.y + 10., r.w - 16., 50.); let h = u.hit(b, Act::Cmd(Cmd::Mode(Mode::Title))); u.inked(b, 6., if on { 0.16 } else if h { 0.1 } else { 0.06 }); let x = u.at(b, 9., 18.) + 9.; u.icon(Icon::Title, x, b.cy(), 18., ink);
          let t = if self.doc.title.title.is_empty() { self.l("أضف صفحة عنوان", "Add a title page").to_string() } else { self.doc.title.title.clone() }; let q = u.part(b, 38., b.w - 46.); u.text(rect(q.x, b.y + 5., q.w, 22.), &t, UI_BOLD, 13., c, Side::Start); u.text(rect(q.x, b.y + 26., q.w, 18.), self.l("صفحة العنوان", "Title Page"), UI, 11., m, Side::Start); }
        r.top(66.); let n = self.pages.scenes.len(); let h = r.top(36.); self.heading(u, h.inset(16., 4.), self.l("المشاهد", "Scenes"), n);
        if n == 0 { u.para(r.inset(16., 6.), self.l("اكتب «داخلي.» أو «خارجي.» في أول السطر ليبدأ مشهد جديد.", "Type داخلي. or خارجي. at the start of a line to begin a scene."), UI, 13., m, 21., 5); return }
        let here = if on { None } else { self.scene() }; const H: f32 = 48.;
        // The list follows the writer from scene to scene.
        if self.slide_nav != here { self.slide_nav = here; if let Some(i) = here { let s = &mut self.scroll[Zone::Nav as usize]; let y = i as f32 * H; if y < s.to { s.to = y } else if y + H + 16. > s.to + r.h { s.to = y + H + 16. - r.h } } }
        let (top, clip) = self.scroller(u, Zone::Nav, r);
        for i in (((r.y - top) / H).max(0.) as usize)..n {
            let y = top + 2. + i as f32 * H; if y > r.bottom() { break } let b = rect(r.x + 8., y, r.w - 16., H - 1.); let s = self.pages.scenes[i].clone(); let tip = u.width(&s.text, UI_BOLD, 13.) > b.w - 56.; let h = u.spot(b, Act::Scene(i), Cursor::Arrow, tip.then(|| s.text.clone()));
            if here == Some(i) { u.inked(b, 6., 0.12) } else if h { u.wash(b, 6., 0.05) } let k = if here == Some(i) { ink } else { m }; let no = u.part(b, 6., 22.); let t = self.num(i + 1); u.text(rect(no.x, y + 5., no.w, 18.), &t, UI, 11., k, Side::Middle); u.icon(Self::part_icon(s.part), no.cx(), y + 32., 12., k);
            let color = self.color(s.block); let w = b.w - 38. - if color > 0 { 24. } else { 10. }; let q = u.part(b, 38., w); let name = if !s.location.is_empty() { s.location.as_str() } else if !s.text.is_empty() { s.text.as_str() } else { self.l("بلا عنوان", "Untitled") }; u.text(rect(q.x, y + 4., q.w, 22.), name, UI_BOLD, 13., c, Side::Start);
            let sub = [s.place.as_str(), &s.time].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("، "); let p = s.span.start.floor() as usize + 1; let page = if u.en { format!("p. {p}") } else { format!("ص {}", self.num(p)) }; let row = rect(q.x, y + 25., q.w, 18.); u.text(row, &page, UI, 11., m, Side::End); u.text(u.part(row, 0., q.w - 44.), &sub, UI, 11., m, Side::Start);
            if color > 0 { let c = u.t.colors[color]; let x = u.at(b, b.w - 16., 8.); u.c.round(rect(x, b.cy() - 4., 8., 8.), 4., c) }
        }
        self.scrolled(u, Zone::Nav, n as f32 * H + 18., clip);
    }

    // MARK: checker and statistics

    fn side(&mut self, u: &mut U, mut r: Rect) {
        let (c, m, ink) = (u.t.text, u.t.muted, u.t.ink);
        if self.panel == Panel::Checker {
            let n = self.check.issues.len(); let fixes = self.check.issues.iter().filter(|i| i.fix.is_some()).count(); let h = r.top(40.); self.heading(u, h.inset(16., 6.), self.l("المدقق", "Checker"), n);
            if n == 0 { u.text(r.top(30.).inset(16., 0.), self.l("السيناريو مطابق للمعيار.", "This script follows the standard."), UI, 13., m, Side::Start); return }
            if fixes > 0 { let t = if u.en { format!("Fix {fixes} automatically") } else { format!("تصحيح {} تلقائيًا", self.num(fixes)) }; let w = u.width(&t, UI, 13.) + 28.; let a = r.top(38.); u.button(u.part(rect(a.x, a.y + 2., a.w, 28.), 16., w), &t, Act::Cmd(Cmd::FixAll)) }
            let (top, clip) = self.scroller(u, Zone::Side, r); let mut y = top + 4.;
            for i in 0..n {
                let it = self.check.issues[i].clone(); let text = if u.en { &it.en } else { &it.ar }; let w = r.w - 58.; let lines = if y > r.bottom() + 400. { 1 } else { u.l.wrap(text, &[(0..text.len(), UI)], 12., w, !u.en).len() }; let h = 40. + lines as f32 * 20. + if it.fix.is_some() { 22. } else { 0. };
                if y < r.bottom() && y + h > r.y {
                    let b = rect(r.x + 8., y, r.w - 16., h - 2.); if u.hit(b, Act::Issue(i)) { u.wash(b, 6., 0.05) } let (icon, k) = match it.severity { Severity::Error => (Icon::Error, u.t.red), Severity::Warning => (Icon::Warning, u.t.amber), Severity::Note => (Icon::Info, m) }; let x = u.at(b, 8., 14.) + 7.; u.icon(icon, x, y + 19., 14., k);
                    let q = u.part(b, 31., w); let line = self.doc.blocks.get(it.block).map_or("…", |b| b.text.split('\n').next().unwrap_or("")).to_string(); u.text(rect(q.x, y + 8., q.w, 22.), if line.is_empty() { "…" } else { &line }, UI, 13., c, Side::Start); u.para(rect(q.x, y + 30., q.w, 60.), text, UI, 12., m, 20., 9);
                    if it.fix.is_some() { u.link(rect(q.x, y + 30. + lines as f32 * 20., q.w, 22.), self.l("تصحيح", "Fix"), Act::Fix(i), 12.5) }
                } y += h;
            }
            self.scrolled(u, Zone::Side, y - top + 16., clip); return;
        }
        let Some(o) = self.check.overview.clone() else { return }; let (top, clip) = self.scroller(u, Zone::Side, r); let a = rect(r.x + 16., top, r.w - 32., 0.); let mut y = top + 6.;
        self.heading(u, rect(a.x, y, a.w, 34.), self.l("الإحصاءات", "Statistics"), o.words); y += 40.;
        for (t, n) in [(self.l("الصفحات", "Pages").to_string(), self.pages.pages.len()), (self.l("المشاهد", "Scenes").into(), o.scenes), (self.l("كلمات هذه الجلسة", "Words this session").into(), self.session_words())] { let q = rect(a.x, y, a.w, 22.); u.text(q, &t, UI, 13., m, Side::Start); let n = self.num(n); u.text(q, &n, UI_BOLD, 13., c, Side::End); y += 30. }
        for (ar, en, x, br, bn, z) in [("حوار", "Dialogue", o.dialogue, "وصف", "Action", o.action), ("داخلي", "Interior", o.interior, "خارجي", "Exterior", o.exterior), ("نهار", "Day", o.day, "ليل", "Night", o.night)] {
            let q = rect(a.x, y, a.w, 20.); let (p, s) = (format!("{} {}", self.l(ar, en), self.num(x)), format!("{} {}", self.l(br, bn), self.num(z))); u.text(q, &p, UI, 12., m, Side::Start); u.text(q, &s, UI, 12., m, Side::End);
            let b = rect(a.x, y + 23., a.w, 5.); if x + z > 0 { let w = a.w * x as f32 / (x + z) as f32; u.c.round(u.part(b, 0., (w - 1.).max(0.)), 2., ink); u.inked(u.part(b, w + 1., (a.w - w - 1.).max(0.)), 2., 0.3) } else { u.wash(b, 2., 0.08) } y += 40.;
        }
        y += 12.; let n = self.check.speakers.len(); self.heading(u, rect(a.x, y, a.w, 34.), self.l("الشخصيات", "Characters"), n); y += 40.;
        if n == 0 { u.para(rect(a.x, y, a.w, 50.), self.l("تظهر هنا كل شخصية بمجرد أن تتكلم.", "Each character appears here once they speak."), UI, 13., m, 21., 3); y += 50. }
        let most = self.check.speakers.first().map_or(1, |s| s.words).max(1);
        for i in 0..n { if y < r.bottom() && y + 58. > r.y {
            let s = self.check.speakers[i].clone(); u.text(rect(a.x, y, a.w, 22.), &s.name, UI_BOLD, 13., c, Side::Start); u.c.round(u.part(rect(a.x, y + 24., a.w, 4.), 0., (a.w * s.words as f32 / most as f32).max(3.)), 2., ink);
            let t = if u.en { format!("{} words, {} speeches, {} scenes", s.words, s.speeches, s.scenes) } else { format!("{} كلمة، {} مرة كلام، {} مشهد", self.num(s.words), self.num(s.speeches), self.num(s.scenes)) }; u.text(rect(a.x, y + 31., a.w, 18.), &t, UI, 11.5, m, Side::Start);
        } y += 60. }
        self.scrolled(u, Zone::Side, y - top + 12., clip);
    }

    // MARK: the bar under the page

    fn bar(&mut self, u: &mut U, r: Rect) {
        let (c, m, ink, line) = (u.t.text, u.t.muted, u.t.ink, u.t.line); u.c.fill(rect(r.x, r.y, r.w, 1.), line); let a = r.inset(12., 0.); let mut end = a.w;
        let z = self.num((self.shown * 100.).round() as i32); let t = if u.en { format!("{z}%") } else { format!("٪{z}") }; end -= 38.; u.text(u.part(a, end, 38.), &t, UI, 12., m, Side::End);
        end -= 104.; { let b = u.part(rect(a.x, a.cy() - 10., a.w, 20.), end, 96.); u.spot(b, Act::Zoom, Cursor::Arrow, Some(format!("{}: Ctrl+9", self.l("ملء العرض", "Fit width")))); let i = b.inset(6., 0.); let k = ((self.shown - 0.5) / 2.5).clamp(0., 1.); u.wash(rect(i.x, i.cy() - 1.5, i.w, 3.), 1.5, 0.16); u.c.round(u.part(rect(i.x, i.cy() - 1.5, i.w, 3.), 0., i.w * k), 1.5, ink); let x = u.at(i, i.w * k - 6., 12.); u.c.round(rect(x, i.cy() - 6., 12., 12.), 6., ink) }
        let kinds: Vec<(Kind, f32)> = Kind::ALL.iter().map(|&k| (k, u.width(self.l(k.arabic(), k.english()), UI, 12.5) + 18.)).collect(); let need: f32 = kinds.iter().map(|k| k.1 + 2.).sum();
        let (p, n) = (self.pages.starts.get(self.doc.index()).map_or(0, |s| s.0) + 1, self.pages.pages.len()); let t = if u.en { format!("Page {p} of {n}") } else { format!("صفحة {} من {}", self.num(p), self.num(n)) }; let w = u.width(&t, UI, 12.);
        if end - w - 14. > need { end -= w + 14.; u.text(u.part(a, end, w + 1.), &t, UI, 12., m, Side::Start); }
        // What Return and Tab will do from here.
        let (k, empty) = (self.doc.kind(), self.doc.text(self.doc.index()).is_empty()); let hints: Vec<(&str, Kind)> = vec![("⏎", flow::on_return(k, empty).kind()), ("⇥", flow::on_tab(k, empty).kind())]; let ws: Vec<f32> = hints.iter().map(|h| u.width(self.l(h.1.arabic(), h.1.english()), UI, 12.) + 34.).collect(); let w: f32 = ws.iter().sum();
        if end - w - 10. > need { end -= w + 10.; let mut x = end; for ((s, k), w) in hints.into_iter().zip(ws) { let q = u.part(a, x, w); let cx = u.at(q, 2., 12.) + 6.; if s == "⏎" { u.arrow(Icon::Return, cx, a.cy(), 14., ink) } else { u.arrow(Icon::TabKey, cx, a.cy(), 14., ink) } u.text(u.part(q, 20., w - 20.), self.l(k.arabic(), k.english()), UI, 12., m, Side::Start); x += w } }
        let mut x = 0.; let page = u.t.page;
        for (i, (k, w)) in kinds.into_iter().enumerate() { if x + w > end - 6. { break } let b = u.part(rect(a.x, a.cy() - 12.5, a.w, 25.), x, w); let on = k == self.doc.kind(); let t = self.l(k.arabic(), k.english()); let h = u.spot(b, Act::Cmd(Cmd::Kind(k)), Cursor::Arrow, Some(format!("Ctrl+{}", i + 1))); if on { u.c.round(b, 6., ink) } else if h { u.wash(b, 6., 0.06) } u.text(b, t, UI, 12.5, if on { page } else { c }, Side::Middle); x += w + 2. }
    }
    fn finder(&mut self, u: &mut U, r: Rect) {
        let (m, line) = (u.t.muted, u.t.line); u.c.fill(rect(r.x, r.bottom() - 1., r.w, 1.), line); let a = rect(r.x + 12., r.y + 8., r.w - 24., 28.); let w = ((a.w - 390.) / 2.).clamp(90., 210.); let mut x = 0.;
        self.field_box(u, u.part(a, x, w), Id::Find, self.l("بحث", "Find").to_string().as_str(), false, true, 13.); x += w + 8.;
        if !self.query.is_empty() { let n = self.found.len(); let i = if n == 0 { 0 } else { self.found_at + 1 }; let t = if u.en { format!("{i} of {n}") } else { format!("{} من {}", self.num(i), self.num(n)) }; u.text(u.part(a, x, 62.), &t, UI, 12., m, Side::Start); } x += 66.;
        for (i, ar, en, c) in [(Icon::Up, "السابق", "Previous", Cmd::FindBack), (Icon::Down, "التالي", "Next", Cmd::FindNext)] { let b = u.part(a, x, 28.); if u.spot(b, Act::Cmd(c), Cursor::Arrow, Some(self.l(ar, en).into())) { u.wash(b, 5., 0.07) } let c = u.t.text; u.icon(i, b.cx(), b.cy(), 17., c); x += 30. } x += 6.;
        self.field_box(u, u.part(a, x, w), Id::Replace, self.l("استبدال بـ", "Replace with").to_string().as_str(), false, true, 13.); x += w + 8.;
        for (ar, en, c) in [("استبدال", "Replace", Cmd::Replace), ("استبدال الكل", "Replace All", Cmd::ReplaceAll)] { let t = self.l(ar, en); let w = u.width(t, UI, 13.) + 24.; u.button(u.part(a, x, w), t, Act::Cmd(c)); x += w + 6. }
        let b = u.part(a, a.w - 28., 28.); if u.spot(b, Act::Cmd(Cmd::CloseFind), Cursor::Arrow, Some(self.l("إغلاق", "Close").into())) { u.wash(b, 5., 0.07) } let c = u.t.text; u.icon(Icon::Close, b.cx(), b.cy(), 17., c);
    }

    // MARK: the page

    fn write(&mut self, u: &mut U, r: Rect) {
        self.scroll[Zone::Page as usize].area = r; self.fit(); let (g, k) = (self.sheet(), self.scale()); let pad = self.page_pad(); let height = self.pages.height(&g) as f32 * k + pad * 2.; self.scroll[Zone::Page as usize].max = (height - r.h).max(0.); self.settle(u.l);
        let desk = u.t.desk; u.c.fill(r, desk); u.spot(r, Act::Page, Cursor::Text, None); let (top, clip) = self.scroller(u, Zone::Page, r); let left = self.page_left(r); self.sheets(u, r, left, top + pad, k, true);
        let calm = self.popup.is_some() || self.dialog.is_some();
        if self.doc.is_empty() || !self.preedit.is_empty() {
            let (x, y) = self.pages.caret(&self.doc, u.l, &g, self.doc.head); let (x, y) = (left + x as f32 * k, top + pad + y as f32 * k); let ink = u.t.paper(self.prefs.borrow().view.white).ink; let c = rect(x - 0.9, y + 2. * k, 1.8, (LINE as f32 - 4.) * k); self.out.retain(|o| !matches!(o, Out::Caret(_))); self.out.push(Out::Caret(c));
            // Letters still being composed sit in a small box at the caret.
            if !self.preedit.is_empty() { let t = self.preedit.clone(); let w = u.width(&t, UI, 14. * k) + 8.; let b = rect(x - w, y, w, LINE as f32 * k); let (p, t2) = (u.t.panel, u.t.text); u.c.round(b, 3., p); u.text(b, &t, UI, 11. * k, t2, Side::Middle); u.c.fill(rect(b.x, b.bottom() - 2., b.w, 1.5), ink) }
            else if self.active && self.field.is_none() && self.blink && !calm { u.c.fill(c, ink) }
        }
        self.scrolled(u, Zone::Page, height, clip); self.suggestion_list(u, left, top + pad, k);
    }
    /// The sheets in sight, at a scale and place.
    fn sheets(&mut self, u: &mut U, view: Rect, left: f32, top: f32, k: f32, live: bool) {
        let g = self.sheet(); let white = self.prefs.borrow().view.white; let t = u.t.paper(white); let step = (g.height + GAP) as f32 * k; let (w, h) = (g.width as f32 * k, g.height as f32 * k); let n = self.pages.pages.len() + self.pages.lead; let skip = if live { 0 } else { self.pages.lead };
        let first = ((view.y - top) / step).floor().max(0.) as usize; let (sel_a, sel_z) = self.doc.range();
        for i in first..n - skip {
            let y = top + i as f32 * step; if y > view.bottom() { break } let i = i + skip; let s = rect(left, y, w, h); u.c.shadow(s, 2., 9., u.t.shade); u.c.fill(s, t.page);
            if i < self.pages.lead { for r in paper::title(&self.doc.title, u.l, &g) { u.l.draw(&mut u.c, &r.line, left + r.x as f32 * k, y + r.y as f32 * k, k, r.size, t.text, 1.) } continue }
            let p = i - self.pages.lead; let seen = (((view.y - y) / k) as f64, ((view.bottom() - y) / k) as f64); let rows = paper::page(&self.doc, &mut self.pages, u.l, &g, p, seen);
            for r in &rows {
                let (x, base) = (left + r.x as f32 * k, y + r.y as f32 * k); let mut c = if r.tone == Tone::App { t.ink } else { t.text };
                if let (true, Some((b, row))) = (live, r.from) {
                    let range = self.pages.lines(b)[row].clone(); let line_top = base - paper::base(u.l, self.doc.blocks[b].kind) as f32 * k; let tall = LINE as f32 * k; let mut patch = |a: Pos, z: Pos, c: Color, alpha: f32, tail: bool| {
                        if a > pos(b, range.end) || z < pos(b, range.start) || a >= z { return } let (from, to) = (if a.block < b { range.start } else { a.at.max(range.start) }, if z.block > b { range.end } else { z.at.min(range.end) });
                        for (q, w) in covered(&r.line, from - range.start..to.max(from) - range.start) { u.c.tint(rect(x + q * k, line_top, w * k, tall), c, alpha) }
                        // A selected line end shows as a sliver, so empty lines can be seen to be selected.
                        if tail && z > pos(b, range.end) && to == range.end { u.c.tint(rect(x - 5. * k, line_top, 5. * k, tall), c, alpha) }
                    };
                    for (n, &(a, z)) in self.found.iter().enumerate() { if a.block == b { patch(a, z, t.colors[3], if n == self.found_at { 0.75 } else { 0.3 }, false) } }
                    if sel_a != sel_z { patch(sel_a, sel_z, t.ink, 0.24, true) }
                }
                if !live { c = if r.tone == Tone::App { t.ink } else { t.text } }
                u.l.draw(&mut u.c, &r.line, x, base, k, r.size, c, 1.); for &(q, w, up) in &r.rules { u.c.fill(rect(x + q as f32 * k, base - up as f32 * k, w as f32 * k, (0.8 * k).max(1. / u.c.s)), c) }
            }
            for f in self.pages.pages[p].fragments.clone() {
                let top = y + (g.top + f.y) as f32 * k; if f.from == 0 && self.doc.blocks[f.block].bookmark { let (x, w, h) = (left + 20. * k, 9. * k, 15. * k); let y = top + 3. * k; u.c.polygon(&[(x, y), (x + w, y), (x + w, y + h), (x + w / 2., y + h * 0.73), (x, y + h)], t.ink) }
                if !live || f.block != self.doc.index() { continue }
                // The lane: where the current element lives on the page.
                let e = standard::element(self.doc.kind()); let (a, z) = (left + (g.outer + e.end) as f32 * k, left + (g.width - g.binding - e.start) as f32 * k); let h = (f.to - f.from) as f32 * LINE as f32 * k; u.c.fill(rect(z + 5. * k, top + 2. * k, 2.5 * k, h - 4. * k), t.ink); u.c.tint(rect(a - 6. * k, top + 2. * k, k, h - 4. * k), t.ink, 0.35);
                if f.from == 0 {
                    for x in [z + 5. * k, a - 6. * k] { u.c.tint(rect(x, y + (g.top as f32 - 18.) * k, 1.5 * k, 8. * k), t.ink, 0.35) }
                    if !(self.doc.kind() == Kind::Scene && self.doc.settings.scene_numbers) { let q = rect(left + (g.width - g.binding + 18.) as f32 * k, top, (g.binding as f32 - 22.) * k, LINE as f32 * k); let name = self.l(self.doc.kind().arabic(), self.doc.kind().english()).to_string(); let l = u.line(&name, UI, 10.5, !u.en); let base = q.y + u.l.baseline(UI, 10.5 * k, q.h); u.l.draw(&mut u.c, &l, q.x, base, k, 10.5, t.ink, 1.) }
                }
            }
        }
    }
    fn pane(&mut self, u: &mut U, r: Rect) {
        let (desk, line) = (u.t.desk, u.t.line); u.c.fill(r, desk); u.c.fill(u.part(r, 0., 1.), line); u.spot(r, Act::Pane, Cursor::Hand, None); let g = self.sheet(); let k = ((r.w - 36.) / g.width as f32).clamp(0.4, 1.4); let i = Zone::Pane as usize;
        if (k - self.pane_scale).abs() > 0.001 { let q = k / self.pane_scale; self.scroll[i].at *= q; self.scroll[i].to *= q; self.pane_scale = k }
        let height = (self.pages.pages.len() as f64 * (g.height + GAP) - GAP) as f32 * k + 44.; let s = &mut self.scroll[i]; s.at = s.at.min((height - r.h).max(0.)); let (top, clip) = self.scroller(u, Zone::Pane, r); self.sheets(u, r, r.x + (r.w - g.width as f32 * k) / 2., top + 22., k, false); self.scrolled(u, Zone::Pane, height, clip);
    }
    fn suggestion_list(&mut self, u: &mut U, left: f32, top: f32, k: f32) {
        if self.suggestions.is_empty() { return } let g = self.sheet(); let (x, y) = self.pages.caret(&self.doc, u.l, &g, self.doc.head); let (x, y) = (left + x as f32 * k, top + y as f32 * k); let h = self.suggestions.len() as f32 * 28. + 10.; let w = 236.; let below = y + LINE as f32 * k + 5.;
        let r = rect((x - w + 12.).clamp(4., self.size.w - w - 4.), if below + h > self.size.h { y - h - 5. } else { below }, w, h); u.sheet(r); u.hit(r, Act::Nothing);
        for i in 0..self.suggestions.len() { let b = rect(r.x + 5., r.y + 5. + i as f32 * 28., w - 10., 28.); u.hit(b, Act::Suggest(i)); if self.pick == Some(i) { u.inked(b, 5., 0.18) } let c = u.t.text; let t = self.suggestions[i].label.clone(); let en = std::mem::replace(&mut u.en, false); u.text(b.inset(9., 0.), &t, UI, 14., c, Side::Start); u.en = en }
    }

    // MARK: cards

    fn cards(&mut self, u: &mut U, r: Rect) {
        let (desk, c, m, ink) = (u.t.desk, u.t.text, u.t.muted, u.t.ink); u.c.fill(r, desk); let n = self.pages.scenes.len(); if n == 0 { u.text(rect(r.x + 24., r.y + 20., r.w - 48., 30.), self.l("لا توجد مشاهد بعد.", "No scenes yet."), UI, 13., m, Side::Start); return }
        let a = r.inset(24., 0.); let cols = (((a.w + 18.) / 258.).floor() as usize).max(1); let w = (a.w - 18. * (cols - 1) as f32) / cols as f32; const H: f32 = 182.; let (top, clip) = self.scroller(u, Zone::Cards, r); let drag = match self.drag { Drag::Card { from, moved: true, .. } => Some(from), _ => None };
        for i in 0..n {
            let y = top + 24. + (i / cols) as f32 * (H + 18.); if y > r.bottom() || y + H < r.y { continue } let b = u.part(rect(a.x, y, a.w, H), (i % cols) as f32 * (w + 18.), w); let s = self.pages.scenes[i].clone(); let color = self.color(s.block); let edge = u.t.colors[color]; let page = u.t.page;
            u.c.shadow(b, 1., 4., 0.12); u.c.round(b, 8., page); u.c.outline(b, 8., if color > 0 { 1.5 } else { 1. }, edge); let over = u.spot(b, Act::Card(i), Cursor::Grab, None); if drag.is_some_and(|d| d != i) && over { u.c.outline(b, 8., 2., ink) }
            let q = b.inset(14., 0.); let t = self.num(i + 1); let nw = u.width(&t, UI, 12.); u.text(rect(q.x, y + 12., q.w, 22.), &t, UI, 12., ink, Side::Start); let name = if s.text.is_empty() { self.l("بلا عنوان", "Untitled") } else { &s.text }; let lines = u.para(u.part(rect(q.x, y + 12., q.w, 44.), nw + 8., q.w - nw - 8.), name, UI_BOLD, 13., c, 22., 2) as f32;
            let id = self.doc.blocks[s.block].id.clone().unwrap_or_default(); let hint = self.l("ماذا يحدث في هذا المشهد؟", "What happens in this scene?").to_string(); let fy = y + 12. + lines * 22. + 6.; self.field_box(u, rect(q.x, fy, q.w, b.bottom() - 40. - fy), Id::Card(id), &hint, true, false, 13.);
            let f = rect(q.x, b.bottom() - 33., q.w, 22.); for k in 0..6 { let d = u.part(f, k as f32 * 20., 12.); let d = rect(d.x, f.cy() - 6., 12., 12.); let cc = u.t.colors[k]; u.c.round(d, 6., cc); if k == color { u.c.outline(d.inset(-3., -3.), 9., 1.5, c) } u.hit(d.inset(-4., -5.), Act::Dot(i, k as i64)); }
            let e = eighths_label(s.span.eighths, if u.en { Digits::Latin } else { Digits::Arabic }); let e = if u.en { format!("{e} pp") } else { format!("{e} صفحة") }; let ew = u.text(f, &e, UI, 11.5, m, Side::End); let t = self.l("افتح", "Open"); let tw = u.width(t, UI, 11.5); u.link(u.part(f, f.w - ew - 12. - tw, tw + 1.), t, Act::Scene(i), 11.5);
            if drag == Some(i) { u.c.round_tint(b, 8., desk, 0.55) }
        }
        self.scrolled(u, Zone::Cards, 48. + n.div_ceil(cols) as f32 * (H + 18.) - 18., clip);
        if let Some(i) = drag { let (x, y) = self.mouse; let t = format!("{}  {}", self.num(i + 1), self.pages.scenes[i].text); let w = u.width(&t, UI_BOLD, 13.).min(260.) + 24.; let b = rect(x - w / 2., y + 10., w, 32.); u.sheet(b); u.text(b.inset(12., 0.), &t, UI_BOLD, 13., c, Side::Start); }
    }

    // MARK: title page

    fn title_view(&mut self, u: &mut U, r: Rect) {
        let (c, m, line) = (u.t.text, u.t.muted, u.t.line); let form = u.part(r, 0., 300.); let view = u.part(r, 300., r.w - 300.); u.c.fill(u.part(form, 299., 1.), line); let (top, clip) = self.scroller(u, Zone::Form, u.part(form, 0., 299.)); let a = rect(form.x + 22., 0., form.w - 44., 0.); let mut y = top + 18.;
        u.text(rect(a.x, y, a.w, 28.), self.l("صفحة العنوان", "Title Page"), UI_BOLD, 17., c, Side::Start); y += 38.;
        let rows: [(&str, &str, Option<Id>, &str); 9] = [("العنوان", "Title", Some(Id::Title), ""), ("النوع", "Kind", Some(Id::Format), "سيناريو فيلم قصير"), ("الصفة", "Credit", None, ""), ("الكتّاب، بينهم فاصلة", "Writers, separated by commas", Some(Id::Writers), ""), ("مأخوذ عن", "Based on", Some(Id::Based), ""), ("المسودة", "Draft", Some(Id::Draft), "المسودة الأولى"), ("التاريخ", "Date", Some(Id::Date), ""), ("للتواصل", "Contact", Some(Id::Contact), ""), ("", "", None, "")];
        for (ar, en, id, hint) in rows {
            if ar.is_empty() { break } u.text(rect(a.x, y, a.w, 20.), self.l(ar, en), UI, 12., m, Side::Start); y += 22.; let tall = if id == Some(Id::Contact) { 66. } else { 31. }; let b = rect(a.x, y, a.w, tall);
            match id.clone() { Some(id) => self.field_box(u, b, id, hint, tall > 40., true, 13.), None => { let h = u.hit(b, Act::Cmd(Cmd::CreditMenu)); let (f, l) = (u.t.field, if h { u.t.ink } else { line }); u.c.round(b, 5., f); u.c.outline(b, 5., 1., l); let t = self.doc.title.credit.clone(); u.text(b.inset(9., 0.), &t, UI, 13., c, Side::Start); let x = u.at(b, b.w - 23., 14.) + 7.; u.icon(Icon::Down, x, b.cy(), 13., m) } } y += tall + 12.;
            if id == Some(Id::Writers) && self.doc.title.writers.len() > 1 { for (team, ar, en) in [(true, "فريق واحد (&)", "As a team (&)"), (false, "كلٌّ على حدة (و)", "Separately (و)")] { let b = rect(a.x, y - 4., a.w, 24.); u.hit(b, Act::Team(team)); let x = u.at(b, 1., 14.); let o = rect(x, b.cy() - 7., 14., 14.); let ink = u.t.ink; if self.doc.title.writers_are_team == team { u.c.round(o, 7., ink); let p = u.t.page; u.c.round(o.inset(4.5, 4.5), 3., p) } else { u.c.outline(o, 7., 1., m) } u.text(u.part(b, 23., b.w - 23.), self.l(ar, en), UI, 13., c, Side::Start); y += 24. } y += 6. }
        }
        let t = self.l("إلى السيناريو", "Go to the script"); let w = u.width(t, UI, 13.) + 36.; u.button(u.part(rect(a.x, y + 4., a.w, 34.), 0., w), t, Act::Cmd(Cmd::Mode(Mode::Write))); y += 58.; self.scrolled(u, Zone::Form, y - top, clip);
        let desk = u.t.desk; u.c.fill(view, desk); let g = self.sheet(); let k = ((view.w - 64.) / g.width as f32).min((view.h - 56.) / g.height as f32); if k <= 0.05 { return } let (w, h) = (g.width as f32 * k, g.height as f32 * k); let s = rect(view.cx() - w / 2., view.cy() - h / 2., w, h); let p = u.t.paper(self.prefs.borrow().view.white); u.c.shadow(s, 2., 9., u.t.shade); u.c.fill(s, p.page);
        let empty = self.doc.title.is_empty(); let sample = TitlePage { title: "العنوان".into(), format: "سيناريو فيلم".into(), writers: vec!["اسم الكاتب".into()], draft: "المسودة الأولى".into(), ..Default::default() };
        for r in paper::title(if empty { &sample } else { &self.doc.title }, u.l, &g) { u.l.draw(&mut u.c, &r.line, s.x + r.x as f32 * k, s.y + r.y as f32 * k, k, r.size, if empty { p.muted } else { p.text }, if empty { 0.55 } else { 1. }) }
    }

    // MARK: welcome

    fn welcome(&mut self, u: &mut U, r: Rect) {
        let (c, m, ink, desk) = (u.t.text, u.t.muted, u.t.ink, u.t.desk); let side = (r.w * 0.38).round(); let b = u.part(r, r.w - side, side); u.c.fill(b, desk); let a = u.part(r, 0., r.w - side); let pad = (r.w * 0.06).max(48.); let mut y = (a.h / 2. - 215.).max(20.);
        let l = u.line("ورق", letters::RUQAA, 84., true); let x = if u.en { a.x + pad } else { a.right() - pad - l.width }; let base = y + u.l.baseline(letters::RUQAA, 84., 126.); u.l.draw(&mut u.c, &l, x, base, 1., 84., ink, 1.); y += 132.;
        let q = |y: f32, h: f32| rect(a.x + pad, y, a.w - 2. * pad, h); u.text(q(y, 28.), self.l("السيناريو العربي بمعيار واحد.", "Arabic screenplays, one standard."), UI, 16., c, Side::Start); y += 54.;
        for (i, ar, en, cmd) in [(Icon::Pen, "سيناريو جديد", "New script", Cmd::New), (Icon::Import, "استيراد من وورد أو PDF أو فاينل درافت", "Import from Word, PDF or Final Draft", Cmd::Import), (Icon::Folder, "فتح…", "Open…", Cmd::Open)] {
            let t = self.l(ar, en); let w = u.width(t, UI, 15.) + 54.; let row = q(y, 44.); let b = u.part(rect(row.x - 10., y, row.w + 20., 44.), 0., w); if u.hit(b, Act::Cmd(cmd)) { u.wash(b, 6., 0.06) } let x = u.at(b, 10., 19.) + 9.5; u.icon(i, x, b.cy(), 19., ink); u.text(u.part(b, 41., w - 46.), t, UI, 15., c, Side::Start); y += 46.
        }
        y += 30.; let row = q(y, 20.); let w = u.text(row, self.l("أو أفلت ملفًا هنا.", "Or drop a file here."), UI, 12., m, Side::Start); u.text(u.part(row, w + 14., 80.), env!("CARGO_PKG_VERSION"), UI, 12., m, Side::Start);
        let i = b.inset(28., 0.); u.text(rect(i.x + 8., b.y + 52., i.w - 16., 24.), self.l("الأخيرة", "Recent"), UI_BOLD, 13., m, Side::Start); let recent: Vec<_> = self.prefs.borrow().recent.iter().take(8).cloned().collect(); let mut y = b.y + 84.;
        if recent.is_empty() { u.text(rect(i.x + 8., y, i.w - 16., 24.), self.l("لا شيء بعد.", "Nothing yet."), UI, 13., m, Side::Start); }
        for (n, p) in recent.iter().enumerate() { let r = rect(i.x, y, i.w, 36.); let t = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); if u.spot(r, Act::Recent(n), Cursor::Arrow, Some(p.display().to_string())) { u.wash(r, 6., 0.06) } u.text(r.inset(8., 0.), &t, UI, 13., c, Side::Start); y += 37. }
        // Language and look can be changed before anything is opened.
        let f = u.part(rect(a.x, r.bottom() - 46., a.w, 26.), pad, a.w - 2. * pad); u.link(f, if u.en { "العربية" } else { "English" }, Act::Cmd(Cmd::English(!u.en)), 12.);
    }
}
