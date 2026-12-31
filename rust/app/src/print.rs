//! Turns sheets into dots for a printer, a strip at a time, so even a long script needs little memory.
use crate::{doc::Doc, gfx::{rect, Canvas}, letters::Letters, pages::Pages, paper::{self, Row}};
use waraq_core::{standard::{self, Sheet}, Block, Settings, TitlePage};

pub struct Job { pub title: TitlePage, pub settings: Settings, pub blocks: Vec<Block>, pub name: String }
pub struct Print { pub sheets: Vec<Vec<Row>>, pub size: Sheet, letters: Letters }
impl Print {
    pub fn new(j: Job) -> Print { let mut letters = Letters::new(); let mut d = Doc::new(j.blocks, j.title, j.settings); let mut p = Pages::default(); p.update(&mut d, &mut letters); let sheets = paper::all(&d, &mut p, &mut letters); Print { sheets, size: standard::sheet(d.settings.paper), letters } }
    /// Draws rows `y..y + h` of a sheet at `k` dots to a point.
    pub fn strip(&mut self, sheet: usize, px: &mut [u32], w: usize, h: usize, y: usize, k: f32) {
        px[..w * h].fill(0xFFFFFF); let mut c = Canvas::new(px, w, h, k); let up = y as f32 / k; let tall = h as f32 / k;
        for r in &self.sheets[sheet] {
            let base = r.y as f32 - up; if base + r.size * 1.5 < 0. || base - r.size * 2. > tall { continue } self.letters.draw(&mut c, &r.line, r.x as f32, base, 1., r.size, 0, 1.);
            for &(x, w, u) in &r.rules { c.fill(rect(r.x as f32 + x as f32, base - u as f32, w as f32, 0.8), 0) }
        }
    }
}
