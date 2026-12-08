//! End-to-end integration tests across all Material Terminal 2.0 core crates:
//! real shell PTY (`mt-pty`), OSC 133 Command Blocks + TrueColor ANSI (`mt-vt`),
//! async SQLite + RAM autocomplete (`mt-history`), lock-free Git inspector (`mt-git`),
//! fail-safe config/themes (`mt-core`), and Space/Tab/Split session persistence (`mt-workspace`).

use material_terminal::core::{AppConfig, BuiltinTheme, ConfigManager, PaneMode};
use material_terminal::git::{GitService, GitUpdate};
use material_terminal::history::AsyncHistory;
use material_terminal::pty::process::ProgramInfo;
use material_terminal::pty::{PtySession, PtySpawnConfig};
use material_terminal::vt::{CommandStatus, TermColor, TerminalEngine};
use material_terminal::workspace::{
    ActivityStatus, SavedSession, SplitAxis, WorkspaceModel, discover_installed_agents,
    load_session, save_session,
};
use std::time::{Duration, Instant};

#[test]
fn live_shell_pty_drives_blocks_truecolor_cwd_git_history_and_workspace() {
    let cwd = std::env::current_dir().expect("cwd");
    let data_dir = std::env::temp_dir().join(format!("mt-v2-int-hooks-{}", std::process::id()));

    // 1. Real PTY + off-UI-thread VTE parser + OSC 133 hooks
    let pty = PtySession::spawn(
        PtySpawnConfig {
            program: Some("/bin/zsh".into()),
            args: Vec::new(),
            working_dir: cwd.clone(),
            cols: 120,
            rows: 32,
            enable_osc133_hooks: true,
            max_blocks: 128,
            scrollback_lines: 2_000,
            initial_mode: PaneMode::Blocks,
            extra_env: Vec::new(),
            custom_data_dir: Some(data_dir.clone()),
        },
        None,
    )
    .expect("spawn zsh pty");

    std::thread::sleep(Duration::from_millis(200));
    let cmd = "printf '\\033[38;2;96;165;250mMATERIAL_V2_OK\\033[0m\\n'";
    pty.engine().lock().start_command_block(cmd.into(), None);
    pty.send_command(cmd);

    let deadline = Instant::now() + Duration::from_secs(6);
    let mut saw_output = false;
    while Instant::now() < deadline {
        if pty.take_dirty() {
            let engine = pty.engine().lock();
            if engine
                .blocks()
                .iter()
                .any(|b| b.plain_output_text().contains("MATERIAL_V2_OK"))
            {
                saw_output = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = std::fs::remove_dir_all(&data_dir);

    assert!(saw_output, "expected TrueColor output inside CommandBlock");

    let engine = pty.engine().lock();
    let block = engine
        .blocks()
        .iter()
        .find(|b| b.plain_output_text().contains("MATERIAL_V2_OK"))
        .expect("command block with marker");
    let has_truecolor = block.output_lines.iter().any(|line| {
        line.spans().iter().any(|s| {
            s.text.contains("MATERIAL_V2_OK") && s.style.fg == TermColor::Rgb(96, 165, 250)
        })
    });
    assert!(has_truecolor, "TrueColor RGB(96,165,250) span must survive");
    assert!(!matches!(block.status, CommandStatus::Error(_)));
    drop(engine);

    // 2. Async SQLite history + instant RAM ghost suffix
    let tmp_db = std::env::temp_dir().join(format!("mt-v2-int-hist-{}.sqlite", std::process::id()));
    let history = AsyncHistory::spawn_at(tmp_db.clone(), None);
    history.record_command(1, 1, "cargo test --workspace", &cwd);
    assert_eq!(
        history.suggest_history_suffix("cargo t"),
        Some("est --workspace".into())
    );
    let _ = std::fs::remove_file(tmp_db);

    // 3. Background Git inspector on this workspace repo
    let git = GitService::spawn(None);
    git.request_repo(1, cwd.clone(), false);
    let mut got_repo = false;
    let git_deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < git_deadline {
        for update in git.poll_updates() {
            if let GitUpdate::RepoInspected {
                info: Some(info), ..
            } = update
            {
                assert!(!info.branch.is_empty());
                got_repo = true;
            }
        }
        if got_repo {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(got_repo, "GitService should report current repo branch");

    // 4. Workspace model: Spaces, Tabs, Split Panes, Activity Status, Session round-trip
    let mut ws = WorkspaceModel::default();
    let prog = ProgramInfo::classify("/bin/zsh");
    let (space_id, tab_id, pane_a) = ws.create_space(
        Some("Material".into()),
        cwd.clone(),
        prog.clone(),
        PaneMode::Blocks,
    );
    assert_eq!(ws.active_space().map(|s| s.id), Some(space_id));
    let pane_b = ws
        .split_pane(
            pane_a,
            SplitAxis::Vertical,
            cwd.clone(),
            prog,
            PaneMode::Stream,
        )
        .expect("split pane");
    assert_ne!(pane_a, pane_b);
    if let Some(p) = ws.panes.get_mut(&pane_b) {
        p.status = ActivityStatus::Done;
        p.custom_title = Some("Build".into());
    }
    assert_eq!(ws.active_space().expect("space").tabs[0].id, tab_id);

    let session_path =
        std::env::temp_dir().join(format!("mt-v2-int-session-{}.json", std::process::id()));
    let saved = SavedSession::from_model(&ws);
    save_session(&session_path, &saved).expect("save session");
    let restored = load_session(&session_path).expect("load session");
    assert_eq!(restored.spaces.len(), 1);
    assert_eq!(restored.spaces[0].name, "Material");
    let _ = std::fs::remove_file(session_path);

    // 5. Fail-safe config & 8 curated themes + CLI agent discovery
    let cfg_dir = std::env::temp_dir().join(format!("mt-v2-int-cfg-{}", std::process::id()));
    let cfg_path = cfg_dir.join("config.toml");
    let (mgr, cfg_err) = ConfigManager::load_or_create_at(cfg_path, None);
    assert!(cfg_err.is_none());
    assert_eq!(BuiltinTheme::ALL.len(), 8);
    let cfg = AppConfig {
        theme: "teal-frost".into(),
        ..Default::default()
    };
    mgr.save(&cfg).expect("save config");
    assert_eq!(mgr.active_tokens().id, "teal-frost");
    let _ = std::fs::remove_dir_all(cfg_dir);

    let agents = discover_installed_agents();
    assert!(!agents.is_empty());

    // 6. Verify TerminalEngine alt-screen transition & restore cleanly
    let mut vt = TerminalEngine::new(cwd, 80, 24, 16, 200, PaneMode::Blocks);
    let _ = vt.process_bytes(b"\x1b[?1049h\x1b[2J\x1b[1;1HALT_SCREEN_TUI");
    assert!(vt.is_alt_screen());
    let row0: String = vt.active_grid().row_cells(0).iter().map(|c| c.ch).collect();
    assert!(row0.contains("ALT_SCREEN_TUI"));
    let _ = vt.process_bytes(b"\x1b[?1049l");
    assert!(!vt.is_alt_screen());
}

#[test]
fn quick_resume_snapshots_restore_multi_space_topology_under_500mb_cap() {
    use material_terminal::snapshot::{HARD_STORAGE_CAP_BYTES, SaveOutcome, SnapshotStore};
    use std::collections::{HashMap, HashSet};

    assert_eq!(HARD_STORAGE_CAP_BYTES, 500 * 1024 * 1024);
    let cwd = std::env::current_dir().expect("cwd");
    let snap_dir = std::env::temp_dir().join(format!("mt-e2e-snaps-{}", std::process::id()));
    let store = SnapshotStore::new(snap_dir.clone(), HARD_STORAGE_CAP_BYTES);

    // 1. Build a multi-space workspace with splits & input drafts
    let mut ws = WorkspaceModel::default();
    let prog = ProgramInfo::classify("/bin/zsh");
    let (_, _, p1) = ws.create_space(
        Some("Backend".into()),
        cwd.clone(),
        prog.clone(),
        PaneMode::Blocks,
    );
    let p2 = ws
        .split_pane(
            p1,
            SplitAxis::Vertical,
            cwd.clone(),
            prog.clone(),
            PaneMode::Stream,
        )
        .expect("split");
    let key1 = ws.panes[&p1].snapshot_key.clone();
    let key2 = ws.panes[&p2].snapshot_key.clone();

    // 2. Populate terminal output + TrueColor ANSI and persist compressed snapshots
    let mut eng1 = TerminalEngine::new(cwd.clone(), 100, 28, 64, 500, PaneMode::Blocks);
    eng1.start_command_block("cargo check".into(), None);
    let _ = eng1.process_bytes(
        b"\x1b]133;C\x07\x1b[38;2;52;211;153mSNAP_RESTORE_OK\x1b[0m\r\n\x1b]133;D;0\x07",
    );
    let out1 = store.save_pane(&key1, &eng1.export_snapshot_data(), &HashSet::new());
    assert!(matches!(out1, SaveOutcome::Saved { .. }));

    let mut eng2 = TerminalEngine::new(cwd.clone(), 100, 28, 64, 500, PaneMode::Stream);
    let _ = eng2.process_bytes(b"stream-scrollback-line-42\r\n");
    let out2 = store.save_pane(&key2, &eng2.export_snapshot_data(), &HashSet::new());
    assert!(matches!(out2, SaveOutcome::Saved { .. }));

    let mut drafts = HashMap::new();
    drafts.insert(p1, "git status".to_string());
    let saved = SavedSession::from_model_with_drafts(&ws, &drafts);

    // 3. Reopen into a fresh WorkspaceModel lazily and hydrate from disk
    let mut ws2 = WorkspaceModel::default();
    let (_, specs) =
        ws2.restore_space_topology(&saved.spaces[0], cwd.clone(), prog, PaneMode::Blocks);
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].input_draft, "git status");

    let mut restored_eng1 = TerminalEngine::new(cwd, 100, 28, 64, 500, PaneMode::Blocks);
    let snap1 = store.load_pane(&specs[0].snapshot_key).expect("load snap1");
    restored_eng1.hydrate_from_snapshot(snap1);
    assert_eq!(restored_eng1.blocks().len(), 1);
    assert_eq!(
        restored_eng1.blocks()[0].plain_output_text(),
        "SNAP_RESTORE_OK"
    );
    assert!(store.usage_bytes() <= HARD_STORAGE_CAP_BYTES);

    let _ = std::fs::remove_dir_all(snap_dir);
}
