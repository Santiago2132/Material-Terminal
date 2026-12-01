//! Fail-safe config loading, persistence, and live `notify` hot-reload watcher.

use super::custom_themes::load_custom_themes_from;
use super::palette::{BuiltinTheme, ThemeTokens};
use super::schema::{AppConfig, default_config_path};
use crossbeam_channel::{Receiver, Sender, unbounded};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Events emitted by the hot-reload configuration watcher to the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigEvent {
    Reloaded(Box<AppConfig>),
    ReloadError(String),
}

/// Manages config loading, saving, validation, custom themes, and background file watching.
pub struct ConfigManager {
    path: PathBuf,
    themes_dir: PathBuf,
    current: Arc<Mutex<AppConfig>>,
    custom_themes: Arc<Mutex<Vec<ThemeTokens>>>,
    rx: Receiver<ConfigEvent>,
    _watcher: Option<RecommendedWatcher>,
}

impl ConfigManager {
    pub fn load_or_create_default(
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> (Self, Option<String>) {
        Self::load_or_create_at(default_config_path(), wake_cb)
    }

    pub fn load_or_create_at(
        path: PathBuf,
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> (Self, Option<String>) {
        let themes_dir = path
            .parent()
            .map(|p| p.join("themes"))
            .unwrap_or_else(|| PathBuf::from("themes"));
        let custom = load_custom_themes_from(&themes_dir);

        let mut startup_warning = None;
        let initial_config = match Self::ensure_and_load(&path, &custom) {
            Ok(cfg) => cfg,
            Err(err) => {
                startup_warning = Some(err);
                AppConfig::default()
            }
        };

        let current = Arc::new(Mutex::new(initial_config));
        let custom_themes = Arc::new(Mutex::new(custom));
        let (tx, rx) = unbounded();
        let watcher = Self::spawn_watcher(
            &path,
            &themes_dir,
            Arc::clone(&current),
            Arc::clone(&custom_themes),
            tx,
            wake_cb,
        );

        (
            Self {
                path,
                themes_dir,
                current,
                custom_themes,
                rx,
                _watcher: watcher,
            },
            startup_warning,
        )
    }

    fn ensure_and_load(path: &Path, custom: &[ThemeTokens]) -> Result<AppConfig, String> {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create config directory: {e}"))?;
            }
            let defaults = AppConfig::default();
            let raw = defaults
                .to_commented_toml()
                .map_err(|e| format!("Failed to serialize default config: {e}"))?;
            fs::write(path, raw)
                .map_err(|e| format!("Failed to write default config.toml: {e}"))?;
            return Ok(defaults);
        }
        Self::parse_and_validate_file(path, custom)
    }

    fn parse_and_validate_file(path: &Path, custom: &[ThemeTokens]) -> Result<AppConfig, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let parsed: AppConfig =
            toml::from_str(&raw).map_err(|e| format!("TOML syntax error in config.toml: {e}"))?;
        parsed.validate_with_custom(custom)?;
        Ok(parsed)
    }

    fn spawn_watcher(
        config_path: &Path,
        themes_dir: &Path,
        current: Arc<Mutex<AppConfig>>,
        custom_themes: Arc<Mutex<Vec<ThemeTokens>>>,
        tx: Sender<ConfigEvent>,
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Option<RecommendedWatcher> {
        let watch_dir = config_path.parent()?.to_path_buf();
        let target_name = config_path.file_name()?.to_os_string();
        let config_path = config_path.to_path_buf();
        let themes_dir = themes_dir.to_path_buf();
        let last_reload = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));

        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else { return };
            if !matches!(
                event.kind,
                EventKind::Modify(_) | EventKind::Create(_) | EventKind::Any
            ) {
                return;
            }
            let touches_target = event.paths.is_empty()
                || event
                    .paths
                    .iter()
                    .any(|p| p.file_name() == Some(&target_name));
            if !touches_target {
                return;
            }
            {
                let mut last = last_reload.lock();
                if last.elapsed() < Duration::from_millis(60) {
                    return;
                }
                *last = Instant::now();
            }

            let refreshed_custom = load_custom_themes_from(&themes_dir);
            *custom_themes.lock() = refreshed_custom.clone();

            match Self::parse_and_validate_file(&config_path, &refreshed_custom) {
                Ok(new_cfg) => {
                    let mut guard = current.lock();
                    if *guard != new_cfg {
                        *guard = new_cfg.clone();
                        let _ = tx.send(ConfigEvent::Reloaded(Box::new(new_cfg)));
                        if let Some(cb) = &wake_cb {
                            cb();
                        }
                    }
                }
                Err(err_msg) => {
                    let _ = tx.send(ConfigEvent::ReloadError(err_msg));
                    if let Some(cb) = &wake_cb {
                        cb();
                    }
                }
            }
        })
        .ok()?;

        watcher
            .watch(&watch_dir, RecursiveMode::NonRecursive)
            .ok()?;
        Some(watcher)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn themes_dir(&self) -> &Path {
        &self.themes_dir
    }

    pub fn current(&self) -> AppConfig {
        self.current.lock().clone()
    }

    pub fn custom_themes(&self) -> Vec<ThemeTokens> {
        self.custom_themes.lock().clone()
    }

    pub fn active_tokens(&self) -> ThemeTokens {
        let cfg = self.current();
        let custom = self.custom_themes();
        cfg.resolve_tokens(&custom)
    }

    pub fn poll_events(&self) -> Vec<ConfigEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        events
    }

    pub fn set_theme_id(&self, theme_id: &str) -> Result<AppConfig, String> {
        let mut cfg = self.current();
        cfg.theme = theme_id.to_string();
        let custom = self.custom_themes();
        cfg.validate_with_custom(&custom)?;
        self.save(&cfg)?;
        Ok(cfg)
    }

    pub fn set_theme(&self, theme: BuiltinTheme) -> Result<AppConfig, String> {
        self.set_theme_id(theme.id())
    }

    pub fn save(&self, cfg: &AppConfig) -> Result<(), String> {
        let custom = self.custom_themes();
        cfg.validate_with_custom(&custom)?;
        let serialized = cfg
            .to_commented_toml()
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        fs::write(&self.path, serialized)
            .map_err(|e| format!("Failed to write {}: {e}", self.path.display()))?;
        *self.current.lock() = cfg.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mt-core-test-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_defaults_validates_all_themes_and_saves() {
        let dir = unique_temp_dir("defaults");
        let path = dir.join("config.toml");
        let (mgr, warn) = ConfigManager::load_or_create_at(path.clone(), None);
        assert!(warn.is_none());
        assert!(path.exists());
        assert_eq!(
            mgr.current().resolved_builtin_theme(),
            BuiltinTheme::AtomSlate
        );

        for t in BuiltinTheme::ALL {
            let updated = mgr.set_theme(t).unwrap();
            assert_eq!(updated.resolved_builtin_theme(), t);
            assert_eq!(mgr.active_tokens().id, t.id());
        }
        let _ = fs::remove_dir_all(dir);
    }
}
