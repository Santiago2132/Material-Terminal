use super::*;

#[test]
fn spawns_real_shell_and_parses_vte_off_ui_thread() {
    if !PathBuf::from("/bin/sh").exists() {
        return;
    }
    let cfg = PtySpawnConfig {
        program: Some("/bin/sh".into()),
        enable_osc133_hooks: false,
        ..Default::default()
    };
    let session = PtySession::spawn(cfg, None).expect("spawn /bin/sh");
    {
        session
            .engine()
            .lock()
            .start_command_block("echo MT_PTY_FAST".into(), None);
    }
    session.send_command("echo MT_PTY_FAST");
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw = false;
    while Instant::now() < deadline {
        let eng = session.engine().lock();
        if eng
            .blocks()
            .iter()
            .any(|b| b.plain_output_text().contains("MT_PTY_FAST"))
        {
            saw = true;
            break;
        }
        drop(eng);
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        saw,
        "expected PTY output parsed directly into SharedTerminal"
    );
}
