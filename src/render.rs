use std::collections::VecDeque;
use std::io::{self, Write};

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
};

use crate::color::ColorScheme;
use crate::utility::{BodySegment, Direction, Uvec2};

pub const FOOD_SYMBOL: char = '\u{25CF}'; // ●

/// Buffered terminal renderer with two distinct update pipelines:
/// - **Monocolor (`O(1)`):** only writes the vacated tail, the new head, and
///   newly spawned food. The rest of the snake body is never touched.
/// - **Multicolor (`O(L)`):** wraps each frame in synchronized-output markers,
///   recolors the snake tail-to-head, and diffs against the previous frame so
///   unchanged `(glyph, color)` cells are skipped.
pub struct Renderer {
    size: Uvec2,
    scheme: ColorScheme,
    buf: Vec<u8>,
    /// Populated only for multicolor schemes to skip unchanged `(char, Color)` cells.
    prev_cells: Vec<Option<(char, Color)>>,
}

impl Renderer {
    pub fn new(size: Uvec2, scheme: ColorScheme) -> Self {
        let cap = if scheme.is_multicolor() {
            size.x * size.y * 24
        } else {
            128
        };
        let prev_cells = if scheme.is_multicolor() {
            vec![None; size.x * size.y]
        } else {
            Vec::new()
        };

        Self { size, scheme, buf: Vec::with_capacity(cap), prev_cells }
    }

    /// Renders the initial snake head and first food item.
    pub fn render_initial(
        &mut self,
        out: &mut impl Write,
        head: &BodySegment,
        food_pos: Uvec2,
    ) -> io::Result<usize> {
        self.buf.clear();
        let mut cursor: Option<Uvec2> = None;
        let mut last_fg: Option<Color> = None;

        let head_glyph = Direction::get_connection(head.from, head.to);
        let head_color = self.scheme.segment_color(0, 1, 0);
        let food_color = self.scheme.food_color();

        self.emit_cell(head.coordinates, head_glyph, Some(head_color), &mut cursor, &mut last_fg)?;
        if self.scheme.is_multicolor() {
            let idx = self.idx(head.coordinates);
            self.prev_cells[idx] = Some((head_glyph, head_color));
        }

        self.emit_cell(food_pos, FOOD_SYMBOL, Some(food_color), &mut cursor, &mut last_fg)?;
        if self.scheme.is_multicolor() {
            let idx = self.idx(food_pos);
            self.prev_cells[idx] = Some((FOOD_SYMBOL, food_color));
        }

        if last_fg.is_some() {
            queue!(self.buf, ResetColor)?;
        }

        out.write_all(self.buf.as_slice())?;
        out.flush()?;
        Ok(2)
    }

    /// Renders one simulation step and returns the number of terminal cells written.
    pub fn render_step(
        &mut self,
        out: &mut impl Write,
        body: &VecDeque<BodySegment>,
        cleared_tail: Option<Uvec2>,
        new_food: Option<Uvec2>,
        step: u64,
    ) -> io::Result<usize> {
        if let Some(mono_fg) = self.scheme.mono_color() {
            self.render_mono_step(out, body.front().unwrap(), cleared_tail, new_food, mono_fg)
        } else {
            self.render_multi_step(out, body, cleared_tail, new_food, step)
        }
    }

    /// Fast O(1) monocolor path: touches at most tail + head + new food.
    fn render_mono_step(
        &mut self,
        out: &mut impl Write,
        head: &BodySegment,
        cleared_tail: Option<Uvec2>,
        new_food: Option<Uvec2>,
        snake_fg: Color,
    ) -> io::Result<usize> {
        self.buf.clear();
        let mut cursor: Option<Uvec2> = None;
        let mut last_fg: Option<Color> = None;
        let mut drawn = 0usize;

        if let Some(pos) = cleared_tail
            && pos != head.coordinates
        {
            self.emit_cell(pos, ' ', None, &mut cursor, &mut last_fg)?;
            drawn += 1;
        }

        let head_glyph = Direction::get_connection(head.from, head.to);
        self.emit_cell(head.coordinates, head_glyph, Some(snake_fg), &mut cursor, &mut last_fg)?;
        drawn += 1;

        if let Some(food_pos) = new_food {
            let food_fg = self.scheme.food_color();
            self.emit_cell(food_pos, FOOD_SYMBOL, Some(food_fg), &mut cursor, &mut last_fg)?;
            drawn += 1;
        }

        if last_fg.is_some() {
            queue!(self.buf, ResetColor)?;
        }

        out.write_all(self.buf.as_slice())?;
        out.flush()?;
        Ok(drawn)
    }

    /// Full-body O(L) multicolor path with synchronized output and cell diffing.
    fn render_multi_step(
        &mut self,
        out: &mut impl Write,
        body: &VecDeque<BodySegment>,
        cleared_tail: Option<Uvec2>,
        new_food: Option<Uvec2>,
        step: u64,
    ) -> io::Result<usize> {
        self.buf.clear();
        // Synchronized update prevents mid-frame tearing on supporting terminals
        // and is safely ignored by terminals that do not implement DEC mode 2026.
        self.buf.extend_from_slice("\x1b[?2026h".as_bytes());

        let mut cursor: Option<Uvec2> = None;
        let mut last_fg: Option<Color> = None;
        let mut drawn = 0usize;

        let head = body.front().unwrap();
        let tail_coord = body.back().unwrap().coordinates;

        if let Some(pos) = cleared_tail
            && pos != head.coordinates
            && pos != tail_coord
        {
            let idx = self.idx(pos);
            if self.prev_cells[idx].is_some() {
                self.emit_cell(pos, ' ', None, &mut cursor, &mut last_fg)?;
                self.prev_cells[idx] = None;
                drawn += 1;
            }
        }

        // Iterate tail -> head so stacked uncoiling segments are overwritten by
        // closer-to-head segments and the head is always emitted last.
        let len = body.len();
        for idx_from_head in (0..len).rev() {
            let seg = &body[idx_from_head];
            if idx_from_head > 0 && body[idx_from_head - 1].coordinates == seg.coordinates {
                continue;
            }
            let glyph = Direction::get_connection(seg.from, seg.to);
            let fg = self.scheme.segment_color(idx_from_head, len, step);
            let cell_idx = self.idx(seg.coordinates);
            if self.prev_cells[cell_idx] != Some((glyph, fg)) {
                self.emit_cell(seg.coordinates, glyph, Some(fg), &mut cursor, &mut last_fg)?;
                self.prev_cells[cell_idx] = Some((glyph, fg));
                drawn += 1;
            }
        }

        if let Some(food_pos) = new_food {
            let food_fg = self.scheme.food_color();
            let cell_idx = self.idx(food_pos);
            if self.prev_cells[cell_idx] != Some((FOOD_SYMBOL, food_fg)) {
                self.emit_cell(food_pos, FOOD_SYMBOL, Some(food_fg), &mut cursor, &mut last_fg)?;
                self.prev_cells[cell_idx] = Some((FOOD_SYMBOL, food_fg));
                drawn += 1;
            }
        }

        if last_fg.is_some() {
            queue!(self.buf, ResetColor)?;
        }
        self.buf.extend_from_slice("\x1b[?2026l".as_bytes());

        out.write_all(self.buf.as_slice())?;
        out.flush()?;
        Ok(drawn)
    }

    #[inline]
    fn emit_cell(
        &mut self,
        pos: Uvec2,
        ch: char,
        fg: Option<Color>,
        cursor: &mut Option<Uvec2>,
        last_fg: &mut Option<Color>,
    ) -> io::Result<()> {
        if *cursor != Some(pos) {
            queue!(self.buf, MoveTo(pos.x as u16, pos.y as u16))?;
        }
        if let Some(color) = fg
            && *last_fg != Some(color)
        {
            queue!(self.buf, SetForegroundColor(color))?;
            *last_fg = Some(color);
        }
        queue!(self.buf, Print(ch))?;
        *cursor = Some(Uvec2 { x: pos.x + 1, y: pos.y });
        Ok(())
    }

    #[inline]
    fn idx(&self, pos: Uvec2) -> usize {
        pos.y * self.size.x + pos.x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_body<const N: usize>(coords: &[(usize, usize); N]) -> VecDeque<BodySegment> {
        // `coords[0]` is head, `coords[last]` is tail
        coords
            .iter()
            .map(|&(x, y)| {
                BodySegment::new(Uvec2 { x, y }, Direction::Left, Direction::Right)
            })
            .collect()
    }

    #[test]
    fn mono_renderer_updates_only_head_tail_and_new_food() {
        let size = Uvec2 { x: 20, y: 10 };
        let mut renderer = Renderer::new(size, ColorScheme::Green);
        let mut out = Vec::new();

        // Long snake (10 segments), normal step (no food spawned): only tail + head = 2 cells
        let body = make_body(&[
            (10, 5), (9, 5), (8, 5), (7, 5), (6, 5),
            (5, 5), (4, 5), (3, 5), (2, 5), (1, 5),
        ]);
        let drawn = renderer
            .render_step(&mut out, &body, Some(Uvec2 { x: 0, y: 5 }), None, 10)
            .unwrap();
        assert_eq!(drawn, 2);

        // Eating step (no tail cleared, new food spawned): head + new food = 2 cells
        out.clear();
        let drawn = renderer
            .render_step(&mut out, &body, None, Some(Uvec2 { x: 15, y: 3 }), 11)
            .unwrap();
        assert_eq!(drawn, 2);

        // Chasing own tail (cleared == head): only head = 1 cell
        out.clear();
        let drawn = renderer
            .render_step(&mut out, &body, Some(Uvec2 { x: 10, y: 5 }), None, 12)
            .unwrap();
        assert_eq!(drawn, 1);
    }

    #[test]
    fn multi_renderer_recolors_entire_body_on_animated_rainbow() {
        let size = Uvec2 { x: 20, y: 10 };
        let mut renderer = Renderer::new(size, ColorScheme::Rainbow);
        let mut out = Vec::new();

        let body = make_body(&[
            (10, 5), (9, 5), (8, 5), (7, 5), (6, 5),
            (5, 5), (4, 5), (3, 5), (2, 5), (1, 5),
        ]);
        let drawn = renderer
            .render_step(&mut out, &body, Some(Uvec2 { x: 0, y: 5 }), None, 1)
            .unwrap();
        // All 10 body segments drawn on first frame (cleared tail wasn't previously drawn)
        assert_eq!(drawn, 10);

        // Next step shifts the rainbow hue, redrawing the whole body + clearing old tail
        let body2 = make_body(&[
            (11, 5), (10, 5), (9, 5), (8, 5), (7, 5),
            (6, 5), (5, 5), (4, 5), (3, 5), (2, 5),
        ]);
        out.clear();
        let drawn2 = renderer
            .render_step(&mut out, &body2, Some(Uvec2 { x: 1, y: 5 }), None, 2)
            .unwrap();
        assert_eq!(drawn2, 11); // 1 cleared tail + 10 recolored segments
    }
}
