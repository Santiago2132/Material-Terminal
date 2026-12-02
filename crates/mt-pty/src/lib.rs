//! High-performance asynchronous PTY engine that parses VTE directly on the reader thread
//! into an `Arc<Mutex<TerminalEngine>>` with 120Hz wake coalescing.

pub mod process;
pub mod shell_hooks;

use crossbeam_channel::{Receiver, Sender, unbounded};
use mt_core::PaneMode;
use mt_vt::{EngineEvent, TerminalEngine};
use parking_lot::Mutex;
use portable_pty::{ChildKiller, CommandBuilder, PtySize, native_pty_system};
use process::{ProgramInfo, inspect_foreground_process};
use shell_hooks::{ShellFlavor, prepare_shell_launch, prepare_shell_launch_in};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Shared terminal engine mutated directly by the PTY reader thread and read by the GPU renderer.
pub type SharedTerminal = Arc<Mutex<TerminalEngine>>;

/// Semantic events emitted asynchronously to the workspace controller (never raw byte streams).
#[derive(Debug, Clone)]
pub enum PtySemanticEvent {
    Engine(EngineEvent),
    Exited(Option<i32>),
    Error(String),
}

enum PtyControl {
    Write(Vec<u8>),
    Resize(PtySize),
    Shutdown,
}

/// Configuration for spawning a PTY shell or direct CLI agent session.
#[derive(Debug, Clone)]
pub struct PtySpawnConfig {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
    pub cols: u16,
    pub rows: u16,
    pub enable_osc133_hooks: bool,
    pub max_blocks: usize,
    pub scrollback_lines: usize,
    pub initial_mode: PaneMode,
    pub extra_env: Vec<(String, String)>,
    pub custom_data_dir: Option<PathBuf>,
}

impl Default for PtySpawnConfig {
    fn default() -> Self {
        let working_dir = dirs::home_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("/"));
        Self {
            program: None,
            args: Vec::new(),
            working_dir,
            cols: 100,
            rows: 32,
            enable_osc133_hooks: true,
            max_blocks: 500,
            scrollback_lines: 10_000,
            initial_mode: PaneMode::Blocks,
            extra_env: Vec::new(),
            custom_data_dir: None,
        }
    }
}

/// Resolves preferred shell from explicit override, `$SHELL`, or platform defaults.
pub fn resolve_shell_program(override_program: Option<&str>) -> String {
    if let Some(prog) = override_program
        && !prog.trim().is_empty()
    {
        return prog.trim().to_string();
    }
    if let Ok(env_shell) = std::env::var("SHELL")
        && !env_shell.trim().is_empty()
    {
        return env_shell;
    }
    #[cfg(windows)]
    {
        if let Ok(comspec) = std::env::var("COMSPEC")
            && !comspec.trim().is_empty()
        {
            return comspec;
        }
        return "powershell.exe".to_string();
    }
    #[cfg(not(windows))]
    {
        if PathBuf::from("/bin/zsh").exists() {
            "/bin/zsh".to_string()
        } else if PathBuf::from("/bin/bash").exists() {
            "/bin/bash".to_string()
        } else {
            "/bin/sh".to_string()
        }
    }
}

/// Live PTY session owning a background reader+parser thread and a non-blocking writer/resize thread.
pub struct PtySession {
    engine: SharedTerminal,
    control_tx: Sender<PtyControl>,
    event_rx: Receiver<PtySemanticEvent>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    master_fd: Option<i32>,
    flavor: ShellFlavor,
    shell_program: String,
    initial_program: ProgramInfo,
    last_size: PtySize,
    dirty_flag: Arc<AtomicBool>,
}

impl PtySession {
    pub fn spawn(
        config: PtySpawnConfig,
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, String> {
        let shell_program = resolve_shell_program(config.program.as_deref());
        let initial_program = ProgramInfo::classify(&shell_program);
        let enable_hooks = config.enable_osc133_hooks && initial_program.is_shell();
        let launch_plan = match &config.custom_data_dir {
            Some(dir) => prepare_shell_launch_in(&shell_program, &config.args, enable_hooks, dir)?,
            None => prepare_shell_launch(&shell_program, &config.args, enable_hooks)?,
        };

        let pty_system = native_pty_system();
        let initial_size = PtySize {
            rows: config.rows.max(4),
            cols: config.cols.max(10),
            pixel_width: 0,
            pixel_height: 0,
        };
        let pair = pty_system
            .openpty(initial_size)
            .map_err(|e| format!("Failed to open PTY: {e}"))?;

        let mut cmd = CommandBuilder::new(&launch_plan.program);
        for arg in &launch_plan.args {
            cmd.arg(arg);
        }
        if config.working_dir.exists() {
            cmd.cwd(&config.working_dir);
        }
        for (k, v) in &launch_plan.env {
            cmd.env(k, v);
        }
        for (k, v) in &config.extra_env {
            cmd.env(k, v);
        }

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn '{}': {e}", launch_plan.program))?;
        drop(pair.slave);

        let killer = child.clone_killer();
        let master_fd = pair.master.as_raw_fd();
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {e}"))?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to take PTY writer: {e}"))?;
        let master = pair.master;

        let engine = Arc::new(Mutex::new(TerminalEngine::new(
            config.working_dir,
            initial_size.cols as usize,
            initial_size.rows as usize,
            config.max_blocks,
            config.scrollback_lines,
            config.initial_mode,
        )));
        let dirty_flag = Arc::new(AtomicBool::new(true));

        let (event_tx, event_rx) = unbounded::<PtySemanticEvent>();
        let (control_tx, control_rx) = unbounded::<PtyControl>();

        // Combined Reader + VTE Parser + Exit Watcher thread (zero UI-thread byte parsing).
        let reader_engine = Arc::clone(&engine);
        let reader_dirty = Arc::clone(&dirty_flag);
        let reader_tx = event_tx.clone();
        let reader_wake = wake_cb;
        thread::Builder::new()
            .name("mt-pty-reader".to_string())
            .spawn(move || {
                let mut buf = [0u8; 64 * 1024];
                let coalesce = Duration::from_millis(8); // 120 Hz max UI wake rate
                let mut last_wake = Instant::now() - coalesce;

                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let events = {
                                let mut eng = reader_engine.lock();
                                eng.process_bytes(&buf[..n])
                            };
                            reader_dirty.store(true, Ordering::Release);
                            let important = !events.is_empty();
                            for ev in events {
                                if reader_tx.send(PtySemanticEvent::Engine(ev)).is_err() {
                                    break;
                                }
                            }
                            if let Some(cb) = &reader_wake
                                && (important || last_wake.elapsed() >= coalesce)
                            {
                                last_wake = Instant::now();
                                cb();
                            }
                        }
                        Err(err) => {
                            if err.raw_os_error() != Some(5) {
                                let _ = reader_tx.send(PtySemanticEvent::Error(format!(
                                    "PTY read error: {err}"
                                )));
                            }
                            break;
                        }
                    }
                }

                let exit_code = child.wait().ok().map(|status| status.exit_code() as i32);
                let _ = reader_tx.send(PtySemanticEvent::Exited(exit_code));
                reader_dirty.store(true, Ordering::Release);
                if let Some(cb) = &reader_wake {
                    cb();
                }
            })
            .map_err(|e| format!("Failed to spawn mt-pty-reader: {e}"))?;

        // Writer + Resize thread: owns master PTY handle so UI never blocks on write/ioctl.
        let writer_tx = event_tx;
        thread::Builder::new()
            .name("mt-pty-writer".to_string())
            .spawn(move || {
                while let Ok(msg) = control_rx.recv() {
                    match msg {
                        PtyControl::Write(bytes) => {
                            if let Err(err) = writer.write_all(&bytes) {
                                let _ = writer_tx.send(PtySemanticEvent::Error(format!(
                                    "PTY write error: {err}"
                                )));
                                break;
                            }
                            let _ = writer.flush();
                        }
                        PtyControl::Resize(size) => {
                            if let Err(err) = master.resize(size) {
                                let _ = writer_tx.send(PtySemanticEvent::Error(format!(
                                    "PTY resize error: {err}"
                                )));
                            }
                        }
                        PtyControl::Shutdown => break,
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn mt-pty-writer: {e}"))?;

        Ok(Self {
            engine,
            control_tx,
            event_rx,
            killer,
            master_fd,
            flavor: launch_plan.flavor,
            shell_program,
            initial_program,
            last_size: initial_size,
            dirty_flag,
        })
    }

    pub fn engine(&self) -> &SharedTerminal {
        &self.engine
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty_flag.swap(false, Ordering::AcqRel)
    }

    pub fn flavor(&self) -> ShellFlavor {
        self.flavor
    }

    pub fn shell_program(&self) -> &str {
        &self.shell_program
    }

    /// Inspects live foreground process on the PTY, falling back to the launched program.
    pub fn foreground_program(&self) -> ProgramInfo {
        inspect_foreground_process(self.master_fd).unwrap_or_else(|| self.initial_program.clone())
    }

    pub fn size(&self) -> PtySize {
        self.last_size
    }

    pub fn write_bytes(&self, bytes: &[u8]) {
        if !bytes.is_empty() {
            let _ = self.control_tx.send(PtyControl::Write(bytes.to_vec()));
        }
    }

    pub fn send_command(&self, command: &str) {
        if command.contains('\n') && matches!(self.flavor, ShellFlavor::Zsh | ShellFlavor::Bash) {
            let mut payload = Vec::with_capacity(command.len() + 16);
            payload.extend_from_slice(b"\x1b[200~");
            payload.extend_from_slice(command.as_bytes());
            payload.extend_from_slice(b"\x1b[201~\r");
            self.write_bytes(&payload);
        } else {
            let mut payload = Vec::with_capacity(command.len() + 1);
            payload.extend_from_slice(command.as_bytes());
            payload.push(b'\r');
            self.write_bytes(&payload);
        }
    }

    pub fn send_interrupt(&self) {
        self.write_bytes(&[0x03]);
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(10);
        let rows = rows.max(4);
        if cols == self.last_size.cols && rows == self.last_size.rows {
            return;
        }
        let next = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        self.last_size = next;
        self.engine.lock().resize(cols as usize, rows as usize);
        let _ = self.control_tx.send(PtyControl::Resize(next));
    }

    pub fn drain_events(&self) -> Vec<PtySemanticEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.control_tx.send(PtyControl::Shutdown);
        let _ = self.killer.kill();
    }
}

#[cfg(test)]
mod tests;
