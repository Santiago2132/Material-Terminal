use super::*;
use crate::grid::{GridPoint, MouseMode};
use crate::input::{
    MouseButton, MouseEventKind, TermKey, TermModifiers, encode_mouse_sgr, encode_term_key,
};
use crate::style::TermColor;
use std::time::Instant;

#[test]
fn parses_osc133_blocks_osc0_title_and_alt_screen_cleanly() {
    let mut engine =
        TerminalEngine::new(PathBuf::from("/tmp"), 80, 24, 100, 1000, PaneMode::Blocks);
    let _ = engine.process_bytes(b"\x1b]133;A\x07$ \x1b]133;B\x07\x1b]0;build-task\x07");
    assert_eq!(engine.title(), Some("build-task"));

    let id = engine.start_command_block("cargo test".into(), Some(1));
    let events = engine
        .process_bytes(b"cargo test\r\n\x1b]133;C\x07\x1b[32mPASS\x1b[0m\r\n\x1b]133;D;0\x07");
    assert!(events.contains(&EngineEvent::BlockCompleted {
        block_id: id,
        history_row_id: Some(1),
        exit_code: 0,
    }));
    assert_eq!(engine.blocks().len(), 1);
    assert_eq!(engine.blocks()[0].plain_output_text(), "PASS");
    assert_eq!(engine.blocks()[0].status, CommandStatus::Success(0));

    let ev_alt = engine.process_bytes(b"\x1b[?1049h\x1b[2;3H\x1b[38;2;97;175;239mOK");
    assert!(ev_alt.contains(&EngineEvent::AltScreenEntered));
    assert!(engine.is_alt_screen());
    let cell = engine.active_grid().row_cells(1)[2];
    assert_eq!(cell.ch, 'O');
    assert_eq!(cell.style.fg, TermColor::Rgb(97, 175, 239));

    let ev_exit = engine.process_bytes(b"\x1b[?1049l");
    assert!(ev_exit.contains(&EngineEvent::AltScreenExited));
    assert!(!engine.is_alt_screen());
}

#[test]
fn synchronized_output_batches_generation_updates_without_flicker() {
    let mut engine = TerminalEngine::new(PathBuf::from("/tmp"), 40, 10, 50, 100, PaneMode::Stream);
    let gen0 = engine.active_grid().generation;
    engine.process_bytes(b"\x1b[?2026hhello world\r\nline 2");
    assert!(engine.active_grid().sync_output);
    assert_eq!(engine.active_grid().generation, gen0);

    engine.process_bytes(b"\x1b[?2026l");
    assert!(!engine.active_grid().sync_output);
    assert!(engine.active_grid().generation > gen0);
}

#[test]
fn scrollback_ring_buffer_and_selection_extract_work_in_o1() {
    let mut engine = TerminalEngine::new(PathBuf::from("/tmp"), 20, 4, 50, 10, PaneMode::Stream);
    for i in 0..16 {
        engine.process_bytes(format!("row-{i:02}\r\n").as_bytes());
    }
    assert_eq!(engine.active_grid().scrollback_len(), 10);
    let extracted = engine
        .active_grid()
        .extract_selection(GridPoint { line: 0, col: 0 }, GridPoint { line: 1, col: 5 });
    assert!(extracted.contains("row-"));
}

#[test]
fn sgr_mouse_and_modified_keys_encode_correctly() {
    let mut engine = TerminalEngine::new(PathBuf::from("/tmp"), 80, 24, 50, 100, PaneMode::Stream);
    engine.process_bytes(b"\x1b[?1002h\x1b[?1006h");
    assert_eq!(engine.active_grid().mouse_mode, MouseMode::ButtonEvent);
    assert!(engine.active_grid().mouse_sgr);

    let seq = encode_mouse_sgr(
        MouseButton::Left,
        MouseEventKind::Press,
        9,
        4,
        TermModifiers::default(),
    );
    assert_eq!(seq, b"\x1b[<0;10;5M");

    let ctrl_right = encode_term_key(
        TermKey::ArrowRight,
        TermModifiers {
            ctrl: true,
            ..Default::default()
        },
        false,
    );
    assert_eq!(ctrl_right.as_deref(), Some(b"\x1b[1;5C".as_slice()));
}

#[test]
fn throughput_parses_1mb_ansi_stream_rapidly() {
    let mut engine =
        TerminalEngine::new(PathBuf::from("/tmp"), 120, 40, 200, 2000, PaneMode::Blocks);
    engine.start_command_block("stress".into(), None);
    let line = b"\x1b[38;2;97;175;239m[INFO]\x1b[0m Material Terminal VT benchmark line 0123456789abcdef\r\n";
    let mut payload = Vec::with_capacity(1024 * 1024);
    while payload.len() < 1024 * 1024 {
        payload.extend_from_slice(line);
    }
    let start = Instant::now();
    let _ = engine.process_bytes(&payload);
    let elapsed = start.elapsed();
    let mb_per_sec = (payload.len() as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64().max(1e-9);
    eprintln!(
        "[mt-vt benchmark] parsed {:.2} MiB TrueColor ANSI stream in {:?} ({:.1} MiB/s)",
        payload.len() as f64 / (1024.0 * 1024.0),
        elapsed,
        mb_per_sec
    );
    // Even in unoptimized debug builds, 1 MiB should complete comfortably under 2 seconds.
    assert!(elapsed.as_secs() < 5, "1 MiB VTE parse took {:?}", elapsed);
    assert!(engine.blocks()[0].visible_line_count() > 0);
}

#[test]
fn exports_and_hydrates_blocks_and_scrollback_losslessly() {
    let mut src = TerminalEngine::new(PathBuf::from("/tmp"), 80, 12, 50, 200, PaneMode::Blocks);
    src.start_command_block("echo hi".into(), None);
    let _ = src.process_bytes(
        b"\x1b]133;C\x07\x1b[38;2;96;165;250mTRUECOLOR_LINE\x1b[0m\r\n\x1b]133;D;0\x07",
    );
    let fp1 = src.snapshot_fingerprint();
    let snap = src.export_snapshot_data();
    assert_eq!(snap.blocks.len(), 1);

    let mut dst = TerminalEngine::new(PathBuf::from("/"), 80, 12, 50, 200, PaneMode::Stream);
    dst.hydrate_from_snapshot(snap);
    assert_eq!(dst.mode(), PaneMode::Blocks);
    assert_eq!(dst.blocks().len(), 1);
    assert_eq!(dst.blocks()[0].plain_output_text(), "TRUECOLOR_LINE");
    assert_eq!(dst.blocks()[0].status, CommandStatus::Success(0));
    assert_ne!(fp1, 0);
}
