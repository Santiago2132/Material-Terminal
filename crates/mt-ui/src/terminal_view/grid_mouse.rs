//! Mouse selection, SGR 1006 terminal mouse reporting, and scrollback wheel bindings
//! for `TerminalGridElement`.

use crate::state::MaterialApp;
use gpui::{
    DispatchPhase, Entity, Hitbox, MouseButton as GpuiMouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollDelta, ScrollWheelEvent, Window,
};
use mt_vt::{GridPoint, MouseButton, MouseEventKind, MouseMode, TermModifiers, encode_mouse_sgr};

pub(super) struct GridMouseContext {
    pub pane_id: u64,
    pub entity: Entity<MaterialApp>,
    pub hitbox: Hitbox,
    pub origin: Point<Pixels>,
    pub cell_w: f32,
    pub cell_h: f32,
    pub max_cols: usize,
    pub max_rows: usize,
    pub scrollback_len: usize,
    pub scroll_offset: usize,
    pub mouse_mode: MouseMode,
    pub mouse_sgr: bool,
}

pub(crate) fn clamp_point_to_cell(
    origin: Point<Pixels>,
    pos: Point<Pixels>,
    cell_w: f32,
    cell_h: f32,
    max_cols: usize,
    max_rows: usize,
) -> (usize, usize) {
    let col = ((f32::from(pos.x - origin.x)) / cell_w).floor().max(0.0) as usize;
    let row = ((f32::from(pos.y - origin.y)) / cell_h).floor().max(0.0) as usize;
    (
        col.min(max_cols.saturating_sub(1)),
        row.min(max_rows.saturating_sub(1)),
    )
}

pub(super) fn register_grid_mouse_listeners(ctx: GridMouseContext, window: &mut Window) {
    let GridMouseContext {
        pane_id: pid,
        entity,
        hitbox,
        origin,
        cell_w,
        cell_h,
        max_cols,
        max_rows,
        scrollback_len: sb_total,
        scroll_offset,
        mouse_mode,
        mouse_sgr,
    } = ctx;

    let view_start = sb_total.saturating_sub(scroll_offset);
    let to_cell = move |pos: Point<Pixels>| {
        clamp_point_to_cell(origin, pos, cell_w, cell_h, max_cols, max_rows)
    };

    let ent_down = entity.clone();
    let hb_down = hitbox.clone();
    window.on_mouse_event(move |ev: &MouseDownEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble || !hb_down.bounds.contains(&ev.position) {
            return;
        }
        let (col, row) = to_cell(ev.position);
        ent_down.update(cx, |app, cx| {
            if mouse_mode != MouseMode::None && mouse_sgr {
                let seq = encode_mouse_sgr(
                    map_mouse_btn(ev.button),
                    MouseEventKind::Press,
                    col,
                    row,
                    TermModifiers::default(),
                );
                if let Some(pty) = app.ptys.get(&pid) {
                    pty.write_bytes(&seq);
                }
            } else if ev.button == GpuiMouseButton::Left {
                let pt = GridPoint {
                    line: view_start + row,
                    col,
                };
                app.selections.insert(pid, (pt, pt));
                app.selecting_pane = Some(pid);
            }
            cx.notify();
        });
    });

    let ent_move = entity.clone();
    let hb_move = hitbox.clone();
    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble || !hb_move.bounds.contains(&ev.position) {
            return;
        }
        let (col, row) = to_cell(ev.position);
        ent_move.update(cx, |app, cx| {
            if app.selecting_pane == Some(pid)
                && let Some((anchor, _)) = app.selections.get(&pid).copied()
            {
                let pt = GridPoint {
                    line: view_start + row,
                    col,
                };
                app.selections.insert(pid, (anchor, pt));
                cx.notify();
            } else if mouse_mode == MouseMode::AnyEvent && mouse_sgr {
                let seq = encode_mouse_sgr(
                    MouseButton::None,
                    MouseEventKind::Move,
                    col,
                    row,
                    TermModifiers::default(),
                );
                if let Some(pty) = app.ptys.get(&pid) {
                    pty.write_bytes(&seq);
                }
            }
        });
    });

    let ent_up = entity.clone();
    let hb_up = hitbox.clone();
    window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let (col, row) = to_cell(ev.position);
        ent_up.update(cx, |app, cx| {
            if app.selecting_pane == Some(pid) {
                app.selecting_pane = None;
                if let Some(&(a, b)) = app.selections.get(&pid)
                    && a == b
                {
                    app.selections.remove(&pid);
                }
                cx.notify();
            } else if mouse_mode != MouseMode::None
                && mouse_sgr
                && hb_up.bounds.contains(&ev.position)
            {
                let seq = encode_mouse_sgr(
                    map_mouse_btn(ev.button),
                    MouseEventKind::Release,
                    col,
                    row,
                    TermModifiers::default(),
                );
                if let Some(pty) = app.ptys.get(&pid) {
                    pty.write_bytes(&seq);
                }
            }
        });
    });

    let ent_wheel = entity;
    let hb_wheel = hitbox;
    window.on_mouse_event(move |ev: &ScrollWheelEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble || !hb_wheel.bounds.contains(&ev.position) {
            return;
        }
        let delta_lines = match ev.delta {
            ScrollDelta::Lines(pt) => pt.y.round() as i32,
            ScrollDelta::Pixels(pt) => (f32::from(pt.y) / cell_h).round() as i32,
        };
        if delta_lines == 0 {
            return;
        }
        let (col, row) = to_cell(ev.position);
        ent_wheel.update(cx, |app, cx| {
            if mouse_mode != MouseMode::None && mouse_sgr {
                let btn = if delta_lines > 0 {
                    MouseButton::WheelUp
                } else {
                    MouseButton::WheelDown
                };
                let seq = encode_mouse_sgr(
                    btn,
                    MouseEventKind::Press,
                    col,
                    row,
                    TermModifiers::default(),
                );
                if let Some(pty) = app.ptys.get(&pid) {
                    pty.write_bytes(&seq);
                }
            } else {
                let cur = app.scroll_offsets.get(&pid).copied().unwrap_or(0) as i32;
                let next = (cur + delta_lines * 3).clamp(0, sb_total as i32) as usize;
                app.scroll_offsets.insert(pid, next);
                cx.notify();
            }
        });
    });
}

fn map_mouse_btn(btn: GpuiMouseButton) -> MouseButton {
    match btn {
        GpuiMouseButton::Left => MouseButton::Left,
        GpuiMouseButton::Middle => MouseButton::Middle,
        GpuiMouseButton::Right => MouseButton::Right,
        _ => MouseButton::Left,
    }
}
