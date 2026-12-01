//! Custom GPU GPUI `Element` for 120 FPS terminal cell grid rendering using native
//! CoreText/DirectWrite shaping, coalesced background quads, SGR mouse, and scrollback.

use super::grid_mouse::{GridMouseContext, register_grid_mouse_listeners};
use crate::state::MaterialApp;
use crate::theme::{UiTheme, build_mono_font, make_text_run, with_alpha};
use gpui::{
    App, BorderStyle, Bounds, Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior,
    Hsla, InspectorElementId, IntoElement, LayoutId, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Size, Style, TextAlign, TextRun, Window, bounds, point, px, relative, size,
};
use mt_core::ThemeTokens;
use mt_pty::SharedTerminal;
use mt_vt::{CursorShape, GridPoint, MouseMode};

const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 10.0;

pub struct TerminalGridElement {
    pub pane_id: u64,
    pub entity: Entity<MaterialApp>,
    pub engine: SharedTerminal,
    pub theme: UiTheme,
    pub tokens: ThemeTokens,
    pub font_family: String,
    pub font_size: f32,
    pub line_height: f32,
    pub ligatures: bool,
    pub is_focused: bool,
    pub scroll_offset: usize,
    pub selection: Option<(GridPoint, GridPoint)>,
}

pub struct GridPrepaint {
    hitbox: Hitbox,
    origin: Point<Pixels>,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
    rows: usize,
    scrollback_len: usize,
    scroll_offset: usize,
    mouse_mode: MouseMode,
    mouse_sgr: bool,
    bg_quads: Vec<(Bounds<Pixels>, Hsla)>,
    sel_quads: Vec<Bounds<Pixels>>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    cursor: Option<(Bounds<Pixels>, Hsla, bool)>,
}

impl IntoElement for TerminalGridElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TerminalGridElement {
    type RequestLayoutState = ();
    type PrepaintState = GridPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::NamedInteger(
            SharedString::from("mt-term-grid"),
            self.pane_id,
        ))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = Style {
            size: Size {
                width: relative(1.0).into(),
                height: relative(1.0).into(),
            },
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds_px: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds_px, HitboxBehavior::Normal);

        let base_font = build_mono_font(&self.font_family, self.ligatures);
        let font_size_px = px(self.font_size);
        let font_id = window.text_system().resolve_font(&base_font);
        let cell_w = window
            .text_system()
            .advance(font_id, font_size_px, 'M')
            .map(|adv| f32::from(adv.width))
            .unwrap_or(self.font_size * 0.6)
            .max(self.font_size * 0.5);
        let cell_h = (self.font_size * self.line_height)
            .ceil()
            .max(self.font_size + 2.0);

        let inner_w = (f32::from(bounds_px.size.width) - PAD_X * 2.0).max(cell_w * 10.0);
        let inner_h = (f32::from(bounds_px.size.height) - PAD_Y * 2.0).max(cell_h * 4.0);
        let cols = (inner_w / cell_w).floor().max(10.0) as usize;
        let rows = (inner_h / cell_h).floor().max(4.0) as usize;

        // Resize PTY lazily only when cell grid dimensions actually change.
        let pid = self.pane_id;
        self.entity.update(cx, |app, _| {
            let dims = (cols as u16, rows as u16);
            if app.last_terminal_dims.get(&pid).copied() != Some(dims) {
                app.last_terminal_dims.insert(pid, dims);
                if let Some(pty) = app.ptys.get_mut(&pid) {
                    pty.resize(dims.0, dims.1);
                }
            }
        });

        let origin = point(
            bounds_px.origin.x + px(PAD_X),
            bounds_px.origin.y + px(PAD_Y),
        );

        let mut bg_quads = Vec::new();
        let mut sel_quads = Vec::new();
        let mut lines = Vec::with_capacity(rows);

        let sel_norm = self
            .selection
            .map(|(a, b)| if a <= b { (a, b) } else { (b, a) });

        let (scrollback_len, clamped_offset, mouse_mode, mouse_sgr, cursor) = {
            let mut eng = self.engine.lock();
            let grid = eng.active_grid_mut();
            let sb_len = grid.scrollback_len();
            let offset = self.scroll_offset.min(sb_len);
            let view_start = sb_len.saturating_sub(offset);
            let grid_rows = grid.rows().min(rows);

            for r in 0..grid_rows {
                let abs_line = view_start + r;
                let Some(row) = grid.absolute_row(abs_line) else {
                    continue;
                };
                let y = origin.y + px((r as f32) * cell_h);

                // 1. Coalesce non-default cell background quads.
                let mut c = 0;
                while c < row.cells.len() {
                    let (_, bg_opt) = self
                        .theme
                        .resolve_cell_colors(row.cells[c].style, &self.tokens);
                    let Some(bg_col) = bg_opt else {
                        c += 1;
                        continue;
                    };
                    let start_c = c;
                    c += 1;
                    while c < row.cells.len() {
                        let (_, next_bg) = self
                            .theme
                            .resolve_cell_colors(row.cells[c].style, &self.tokens);
                        if next_bg != Some(bg_col) {
                            break;
                        }
                        c += 1;
                    }
                    bg_quads.push((
                        bounds(
                            point(origin.x + px((start_c as f32) * cell_w), y),
                            size(px(((c - start_c) as f32) * cell_w), px(cell_h)),
                        ),
                        bg_col,
                    ));
                }

                // 2. Selection highlight quad for this row.
                if let Some((s_start, s_end)) = sel_norm
                    && abs_line >= s_start.line
                    && abs_line <= s_end.line
                {
                    let c0 = if abs_line == s_start.line {
                        s_start.col
                    } else {
                        0
                    };
                    let c1 = if abs_line == s_end.line {
                        (s_end.col + 1).min(row.cells.len())
                    } else {
                        row.cells.len()
                    };
                    if c1 > c0 {
                        sel_quads.push(bounds(
                            point(origin.x + px((c0 as f32) * cell_w), y),
                            size(px(((c1 - c0) as f32) * cell_w), px(cell_h)),
                        ));
                    }
                }

                // 3. Build UTF-8 string + TextRuns for native GPU shaping.
                let mut text = String::with_capacity(row.cells.len());
                let mut runs: Vec<TextRun> = Vec::with_capacity(8);
                let mut run_start = 0usize;
                let mut run_style = row.cells.first().map(|c| c.style).unwrap_or_default();

                for cell in &row.cells {
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    if !cell.style.sgr_eq(run_style) {
                        let len = text.len() - run_start;
                        if len > 0 {
                            runs.push(make_text_run(
                                len,
                                run_style,
                                &base_font,
                                &self.theme,
                                &self.tokens,
                            ));
                            run_start = text.len();
                        }
                        run_style = cell.style;
                    }
                    text.push(cell.ch);
                }
                let rem = text.len() - run_start;
                if rem > 0 {
                    runs.push(make_text_run(
                        rem,
                        run_style,
                        &base_font,
                        &self.theme,
                        &self.tokens,
                    ));
                }

                if !text.is_empty() {
                    let shaped = window.text_system().shape_line(
                        SharedString::from(text),
                        font_size_px,
                        &runs,
                    );
                    lines.push((point(origin.x, y), shaped));
                }
            }

            let cursor = if offset == 0 && grid.cursor_visible {
                let (cr, cc) = grid.cursor();
                if cr < grid_rows && cc < grid.cols() {
                    let cx_px = origin.x + px((cc as f32) * cell_w);
                    let cy_px = origin.y + px((cr as f32) * cell_h);
                    let (rect, hollow) = match grid.cursor_shape {
                        CursorShape::Block => (
                            bounds(point(cx_px, cy_px), size(px(cell_w), px(cell_h))),
                            !self.is_focused,
                        ),
                        CursorShape::Beam => (
                            bounds(point(cx_px, cy_px), size(px(2.0), px(cell_h))),
                            false,
                        ),
                        CursorShape::Underline => (
                            bounds(
                                point(cx_px, cy_px + px(cell_h - 2.0)),
                                size(px(cell_w), px(2.0)),
                            ),
                            false,
                        ),
                    };
                    Some((rect, with_alpha(self.theme.accent, 0.72), hollow))
                } else {
                    None
                }
            } else {
                None
            };

            let m_mode = grid.mouse_mode;
            let m_sgr = grid.mouse_sgr;
            grid.clear_dirty_flags();
            (sb_len, offset, m_mode, m_sgr, cursor)
        };

        GridPrepaint {
            hitbox,
            origin,
            cell_w,
            cell_h,
            cols,
            rows,
            scrollback_len,
            scroll_offset: clamped_offset,
            mouse_mode,
            mouse_sgr,
            bg_quads,
            sel_quads,
            lines,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for &(quad_bounds, color) in &prepaint.bg_quads {
            window.paint_quad(PaintQuad::new(quad_bounds).background(color));
        }

        let sel_fill = with_alpha(self.theme.selection, 0.72);
        for &sel_bounds in &prepaint.sel_quads {
            window.paint_quad(PaintQuad::new(sel_bounds).background(sel_fill));
        }

        let lh = px(prepaint.cell_h);
        for (pos, line) in &prepaint.lines {
            let _ = line.paint(*pos, lh, TextAlign::Left, None, window, cx);
        }

        if let Some((cursor_bounds, color, hollow)) = prepaint.cursor {
            if hollow {
                window.paint_quad(
                    PaintQuad::new(cursor_bounds)
                        .border_widths(1.0f32)
                        .border_color(color)
                        .border_style(BorderStyle::Solid),
                );
            } else {
                window.paint_quad(PaintQuad::new(cursor_bounds).background(color));
            }
        }

        register_grid_mouse_listeners(
            GridMouseContext {
                pane_id: self.pane_id,
                entity: self.entity.clone(),
                hitbox: prepaint.hitbox.clone(),
                origin: prepaint.origin,
                cell_w: prepaint.cell_w,
                cell_h: prepaint.cell_h,
                max_cols: prepaint.cols,
                max_rows: prepaint.rows,
                scrollback_len: prepaint.scrollback_len,
                scroll_offset: prepaint.scroll_offset,
                mouse_mode: prepaint.mouse_mode,
                mouse_sgr: prepaint.mouse_sgr,
            },
            window,
        );
    }
}
