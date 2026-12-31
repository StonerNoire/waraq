//! Draws into a plain grid of pixels. No graphics card, no browser: this is most of why the app stays small.
//! Coordinates are in the design's own units; the canvas multiplies by the screen's scale.

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn cy(&self) -> f32 { self.y + self.h / 2. }
    pub fn cx(&self) -> f32 { self.x + self.w / 2. }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.bottom() }
    pub fn inset(&self, dx: f32, dy: f32) -> Rect { rect(self.x + dx, self.y + dy, self.w - 2. * dx, self.h - 2. * dy) }
    pub fn meet(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.))
    }
    /// Cuts a strip off the top, and leaves the rest.
    pub fn top(&mut self, h: f32) -> Rect { let r = rect(self.x, self.y, self.w, h); self.y += h; self.h = (self.h - h).max(0.); r }
    pub fn foot(&mut self, h: f32) -> Rect { self.h = (self.h - h).max(0.); rect(self.x, self.bottom(), self.w, h) }
}

/// 0xRRGGBB
pub type Color = u32;
pub fn mix(over: Color, under: Color, t: f32) -> Color {
    let f = |s: u32| { let (a, b) = ((over >> s & 255) as f32, (under >> s & 255) as f32); ((b + (a - b) * t).round() as u32) << s };
    f(16) | f(8) | f(0)
}
#[inline] fn blend(d: &mut u32, c: Color, a: u32) {
    // Two channels at once; `a` runs from 0 to 256.
    let (rb, g) = (*d & 0xFF00FF, *d & 0x00FF00); let b = 256 - a;
    *d = ((rb * b + (c & 0xFF00FF) * a) >> 8 & 0xFF00FF) | ((g * b + (c & 0x00FF00) * a) >> 8 & 0x00FF00);
}

/// How much each pixel of a small shape is covered.
pub struct Mask { pub left: i32, pub top: i32, pub w: usize, pub h: usize, pub data: Box<[u8]> }

pub struct Canvas<'a> { pub px: &'a mut [u32], pub w: usize, pub h: usize, pub s: f32, clip: [i32; 4] }
impl<'a> Canvas<'a> {
    pub fn new(px: &'a mut [u32], w: usize, h: usize, s: f32) -> Canvas<'a> { assert!(px.len() >= w * h); Canvas { px, w, h, s, clip: [0, 0, w as i32, h as i32] } }
    pub fn size(&self) -> Rect { rect(0., 0., self.w as f32 / self.s, self.h as f32 / self.s) }
    fn edges(&self, r: &Rect) -> [i32; 4] { let f = |v: f32| (v * self.s).round() as i32; [f(r.x), f(r.y), f(r.right()), f(r.bottom())] }
    /// Nothing is drawn outside `r` while `f` runs.
    pub fn clip(&mut self, r: Rect) -> [i32; 4] { let old = self.clip; let e = self.edges(&r); self.clip = [e[0].max(old[0]), e[1].max(old[1]), e[2].min(old[2]), e[3].min(old[3])]; old }
    pub fn unclip(&mut self, old: [i32; 4]) { self.clip = old }
    pub fn clipped(&self) -> Rect { let c = self.clip; let s = self.s; rect(c[0] as f32 / s, c[1] as f32 / s, (c[2] - c[0]).max(0) as f32 / s, (c[3] - c[1]).max(0) as f32 / s) }
    pub fn fill(&mut self, r: Rect, c: Color) { self.tint(r, c, 1.) }
    pub fn tint(&mut self, r: Rect, c: Color, a: f32) {
        let mut e = self.edges(&r);
        // A line stays visible however far out the page is zoomed.
        if r.w > 0. && e[2] == e[0] { e[2] += 1 } if r.h > 0. && e[3] == e[1] { e[3] += 1 }
        self.raw(e, c, (a * 256.) as u32)
    }
    fn raw(&mut self, e: [i32; 4], c: Color, a: u32) {
        let (x0, x1) = (e[0].max(self.clip[0]), e[2].min(self.clip[2])); if x1 <= x0 || a == 0 { return }
        for y in e[1].max(self.clip[1])..e[3].min(self.clip[3]) {
            let row = &mut self.px[y as usize * self.w + x0 as usize..y as usize * self.w + x1 as usize];
            if a >= 256 { row.fill(c) } else { for p in row { blend(p, c, a) } }
        }
    }
    pub fn round(&mut self, r: Rect, radius: f32, c: Color) { self.rounded(r, radius, c, 1., None) }
    pub fn round_tint(&mut self, r: Rect, radius: f32, c: Color, a: f32) { self.rounded(r, radius, c, a, None) }
    /// The outline of a rounded box, drawn inside its edge.
    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, c: Color) { self.rounded(r, radius, c, 1., Some(width)) }
    fn rounded(&mut self, r: Rect, radius: f32, c: Color, a: f32, line: Option<f32>) {
        let e = self.edges(&r); if e[2] <= e[0] || e[3] <= e[1] { return }
        let (x0, y0, x1, y1) = (e[0] as f32, e[1] as f32, e[2] as f32, e[3] as f32);
        let rad = (radius * self.s).min((x1 - x0) / 2.).min((y1 - y0) / 2.); let t = line.map(|w| (w * self.s).max(1.)); let full = (a * 256.) as u32;
        let corner = (rad.max(t.unwrap_or(0.))).ceil() as i32 + 1;
        for y in e[1].max(self.clip[1])..e[3].min(self.clip[3]) {
            let edge = y < e[1] + corner || y >= e[3] - corner;
            if !edge {
                match t {
                    None if rad == 0. => { self.raw([e[0], y, e[2], y + 1], c, full); continue }
                    None => { self.raw([e[0], y, e[2], y + 1], c, full); continue }
                    Some(t) => { let t = t.round() as i32; self.raw([e[0], y, e[0] + t, y + 1], c, full); self.raw([e[2] - t, y, e[2], y + 1], c, full); continue }
                }
            }
            if line.is_none() { self.raw([e[0] + corner, y, e[2] - corner, y + 1], c, full) }
            let py = y as f32 + 0.5;
            let mut dot = |x: i32| {
                let px = x as f32 + 0.5;
                // Distance from the edge of the box, negative inside.
                let (qx, qy) = ((px - (x0 + x1) / 2.).abs() - (x1 - x0) / 2. + rad, (py - (y0 + y1) / 2.).abs() - (y1 - y0) / 2. + rad);
                let d = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - rad;
                let mut k = (0.5 - d).clamp(0., 1.);
                if let Some(t) = t { k *= (d + t + 0.5).clamp(0., 1.) }
                blend(&mut self.px[y as usize * self.w + x as usize], c, (k * full as f32) as u32);
            };
            let (a, b) = (e[0].max(self.clip[0]), e[2].min(self.clip[2]));
            if line.is_some() { for x in a..b { dot(x) } } else {
                for x in a..(e[0] + corner).min(b) { dot(x) }
                for x in (e[2] - corner).max(e[0] + corner).max(a)..b { dot(x) }
            }
        }
    }
    /// A soft shadow around a box. The box itself is left alone, because something opaque goes there.
    pub fn shadow(&mut self, r: Rect, dy: f32, blur: f32, a: f32) {
        let e = self.edges(&r); let (b, d) = (blur * self.s, dy * self.s); let n = b.ceil() as i32;
        // What casts it covers its middle, so only the edge and the rounded corners are drawn.
        let round = ((9. * self.s) as i32).min((e[2] - e[0]) / 2).min((e[3] - e[1]) / 2);
        let soft = |v: f32, lo: f32, hi: f32| { let f = |t: f32| { let t = (t / b).clamp(-1., 1.) * 0.5 + 0.5; t * t * (3. - 2. * t) }; f(v - lo) * f(hi - v) };
        let (x0, x1) = ((e[0] - n).max(self.clip[0]), (e[2] + n).min(self.clip[2])); if x1 <= x0 { return }
        let across: Vec<f32> = (x0..x1).map(|x| soft(x as f32 + 0.5, e[0] as f32, e[2] as f32) * a * 256.).collect();
        for y in (e[1] - n).max(self.clip[1])..(e[3] + n + d.ceil() as i32).min(self.clip[3]) {
            let k = soft(y as f32 + 0.5, e[1] as f32 + d, e[3] as f32 + d); let row = y as usize * self.w; let inside = y >= e[1] && y < e[3]; let c = if y < e[1] + round || y >= e[3] - round { round } else { 0 };
            let mut x = x0;
            while x < x1 {
                if inside && x >= e[0] + c && x < e[2] - c { x = e[2] - c; continue }
                blend(&mut self.px[row + x as usize], 0, (across[(x - x0) as usize] * k) as u32); x += 1;
            }
        }
    }
    /// Paints a covered shape with its origin at a pixel.
    pub fn stamp(&mut self, m: &Mask, x: i32, y: i32, c: Color, a: f32) {
        let (x, y) = (x + m.left, y + m.top); let full = (a * 256.) as u32;
        let (x0, x1) = (x.max(self.clip[0]), (x + m.w as i32).min(self.clip[2])); if x1 <= x0 { return }
        for py in y.max(self.clip[1])..(y + m.h as i32).min(self.clip[3]) {
            let src = &m.data[(py - y) as usize * m.w + (x0 - x) as usize..][..(x1 - x0) as usize];
            let dst = &mut self.px[py as usize * self.w + x0 as usize..][..(x1 - x0) as usize];
            for (d, &k) in dst.iter_mut().zip(src) { if k != 0 { blend(d, c, (k as u32 + (k >> 7) as u32) * full >> 8) } }
        }
    }
    /// A filled polygon, for small marks.
    pub fn polygon(&mut self, points: &[(f32, f32)], c: Color) {
        let mut b = tiny_skia::PathBuilder::new();
        for (i, p) in points.iter().enumerate() { let (x, y) = (p.0 * self.s, p.1 * self.s); if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) } }
        b.close();
        if let Some(m) = b.finish().and_then(|p| cover(&p, tiny_skia::Transform::identity(), None)) { self.stamp(&m, 0, 0, c, 1.) }
    }
}

/// Turns an outline into a mask. `stroke` is a pen width, or None to fill.
pub fn cover(p: &tiny_skia::Path, t: tiny_skia::Transform, stroke: Option<f32>) -> Option<Mask> {
    use tiny_skia::{FillRule, LineCap, LineJoin, Stroke, Transform};
    let p = match stroke {
        Some(w) => p.stroke(&Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, t.sx.max(0.01))?,
        None => p.clone(),
    }.transform(t)?;
    let b = p.bounds(); let (l, u) = (b.left().floor() as i32, b.top().floor() as i32);
    let (w, h) = ((b.right().ceil() as i32 - l + 1) as u32, (b.bottom().ceil() as i32 - u + 1) as u32);
    if w > 4000 || h > 4000 { return None }
    let mut m = tiny_skia::Mask::new(w, h)?; m.fill_path(&p, FillRule::Winding, true, Transform::from_translate(-l as f32, -u as f32));
    Some(Mask { left: l, top: u, w: w as usize, h: h as usize, data: m.data().into() })
}
