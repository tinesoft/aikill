//! `~/.aikill/config.toml`: theme/accent, keep-list overrides, and project scan roots.
//!
//! Load/save primitives only. Wiring `t`/`T` toggles and the `--config` flag to these functions
//! is [Model layer: AppState + event loop skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md)'s
//! and [CLI headless surface: implement flags & restore subcommand](../../../.scratch/aikill/issues/37-cli-headless-execution.md)'s
//! job respectively — see [Config persistence](../../../.scratch/aikill/issues/35-config-persistence.md).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aikill_core::{Risk, Target};
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};

/// The scaffold written on first run: defaults with explanatory comments, so hand-editing has
/// something sensible to start from. Kept as a raw string (not a serialized `Config::default()`)
/// because `toml`'s serializer can't emit the prose comments — see [Config
/// schema](../../../.scratch/aikill/issues/11-config-schema.md)'s decision.
const DEFAULT_CONFIG_TOML: &str = r#"[ui]
theme = "dark"      # "dark" | "light" — toggled in-app with `t`
accent = "indigo"   # "indigo" | "teal" | "amber" — cycled in-app with `T`

# Glob patterns, relative to $HOME. A match forces Risk::Keep as a final
# override after the adapter's own classification. Empty by default.
# Edit with `k` in the TUI (shells to $EDITOR on this file) or by hand.
keep_list = []

# Roots walked (beyond each adapter's fixed global paths) to discover
# project-local per-repo targets (Aider's .aider*, .continue/, .clinerules,
# etc.). Config-only in v1 — no CLI override. Unrelated to --root, which
# only overrides adapters' fixed global home-equivalent base.
[[project_scan_roots]]
path = "~"
depth = 2
"#;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Indigo,
    Teal,
    Amber,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ui {
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub accent: Accent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectScanRoot {
    pub path: PathBuf,
    pub depth: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub ui: Ui,
    #[serde(default)]
    pub keep_list: Vec<String>,
    #[serde(default)]
    pub project_scan_roots: Vec<ProjectScanRoot>,
}

impl Default for Config {
    fn default() -> Self {
        toml::from_str(DEFAULT_CONFIG_TOML).expect("DEFAULT_CONFIG_TOML must parse")
    }
}

impl Config {
    /// Serialize and write this config to `path`, creating parent directories as needed. Not a
    /// comment-preserving writer — round-trips the data, not the scaffold's hand-written prose
    /// (per [Config schema](../../../.scratch/aikill/issues/11-config-schema.md): only the
    /// `[ui]` section is ever rewritten by the app itself). Not called yet — the `t`/`T` toggle
    /// wiring that would call this is [Model layer: AppState + event loop
    /// skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md)'s job.
    #[allow(dead_code)]
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let serialized = toml::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serialized)
    }
}

/// Where the config file lives under a given home directory.
pub fn default_path(home: &Path) -> PathBuf {
    home.join(".aikill").join("config.toml")
}

/// The outcome of [`load_or_init`]: the config to use, plus a one-line notice to surface (not an
/// error — every failure mode here degrades to in-memory defaults) when something happened that
/// shouldn't stay silent, e.g. a corrupt file getting backed up.
pub struct LoadResult {
    pub config: Config,
    pub notice: Option<String>,
}

/// Load `path`, scaffolding it with [`DEFAULT_CONFIG_TOML`] if missing, and falling back to
/// defaults (backing up the broken file to `.toml.bak`) if it exists but won't parse.
pub fn load_or_init(path: &Path) -> LoadResult {
    match fs::read_to_string(path) {
        Ok(contents) => match toml::from_str::<Config>(&contents) {
            Ok(config) => LoadResult {
                config,
                notice: None,
            },
            Err(err) => {
                let notice = match backup_corrupt(path) {
                    Ok(backup_path) => format!(
                        "aikill: {} is not valid TOML ({err}); backed up to {} and reset to defaults",
                        path.display(),
                        backup_path.display()
                    ),
                    Err(backup_err) => format!(
                        "aikill: {} is not valid TOML ({err}); could not back it up ({backup_err}), using defaults without saving",
                        path.display()
                    ),
                };
                LoadResult {
                    config: Config::default(),
                    notice: Some(notice),
                }
            }
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let config = Config::default();
            let notice = match scaffold(path) {
                Ok(()) => None,
                Err(write_err) => Some(format!(
                    "aikill: could not write default config to {} ({write_err}); using in-memory defaults",
                    path.display()
                )),
            };
            LoadResult { config, notice }
        }
        Err(err) => LoadResult {
            config: Config::default(),
            notice: Some(format!(
                "aikill: could not read {} ({err}); using in-memory defaults",
                path.display()
            )),
        },
    }
}

fn scaffold(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, DEFAULT_CONFIG_TOML)
}

fn backup_corrupt(path: &Path) -> io::Result<PathBuf> {
    let backup_path = path.with_extension("toml.bak");
    fs::rename(path, &backup_path)?;
    scaffold(path)?;
    Ok(backup_path)
}

/// Build a matcher for `patterns` (gitignore-style globs, relative to `$HOME`).
pub fn keep_list_globset(patterns: &[String]) -> Result<GlobSet, globset::Error> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(pattern)?);
    }
    builder.build()
}

/// Apply the keep-list as a post-adapter override: any `Target` whose path (relative to `home`,
/// forward-slash-joined for portability) matches `patterns` gets `Risk::Keep`, regardless of what
/// its adapter assigned. Callable from both the headless CLI path and the future interactive one
/// — see [Config schema](../../../.scratch/aikill/issues/11-config-schema.md).
pub fn apply_keep_list(mut targets: Vec<Target>, home: &Path, patterns: &[String]) -> Vec<Target> {
    if patterns.is_empty() {
        return targets;
    }
    let globset = match keep_list_globset(patterns) {
        Ok(globset) => globset,
        // A hand-edited config.toml with a bad glob shouldn't take the whole run down — skip the
        // override rather than panicking or erroring.
        Err(_) => return targets,
    };
    for target in &mut targets {
        let relative = target.path.strip_prefix(home).unwrap_or(&target.path);
        let relative_str = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if globset.is_match(&relative_str) {
            target.risk = Risk::Keep;
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use aikill_core::{AgentId, Kind, OrphanStatus};
    use std::time::SystemTime;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aikill-config-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn fixture_target(path: &str, risk: Risk) -> Target {
        Target::new(
            AgentId::Claude,
            PathBuf::from(path),
            Kind::Config,
            1024,
            3,
            SystemTime::now(),
            risk,
            OrphanStatus::NotApplicable,
            "test fixture",
        )
    }

    #[test]
    fn missing_file_scaffolds_and_returns_defaults() {
        let dir = unique_temp_dir("missing");
        let path = dir.join("config.toml");

        let result = load_or_init(&path);

        assert!(result.notice.is_none());
        assert_eq!(result.config, Config::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG_TOML);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trips_saved_config() {
        let dir = unique_temp_dir("roundtrip");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        let mut config = Config::default();
        config.ui.theme = Theme::Light;
        config.ui.accent = Accent::Teal;
        config.keep_list = vec!["Documents/**".to_string()];
        config.save(&path).unwrap();

        let result = load_or_init(&path);

        assert!(result.notice.is_none());
        assert_eq!(result.config, config);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_backs_up_and_falls_back_to_defaults() {
        let dir = unique_temp_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        fs::write(&path, "not valid toml {{{").unwrap();

        let result = load_or_init(&path);

        assert_eq!(result.config, Config::default());
        assert!(result.notice.is_some());
        let backup_path = path.with_extension("toml.bak");
        assert_eq!(
            fs::read_to_string(&backup_path).unwrap(),
            "not valid toml {{{"
        );
        assert!(toml::from_str::<Config>(&fs::read_to_string(&path).unwrap()).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_path_is_dotfile_under_home() {
        let home = Path::new("/home/tine");
        assert_eq!(
            default_path(home),
            PathBuf::from("/home/tine/.aikill/config.toml")
        );
    }

    #[test]
    fn keep_list_forces_risk_keep_on_match() {
        let home = Path::new("/home/tine");
        let target = fixture_target("/home/tine/Documents/secret-notes", Risk::Safe);

        let patterns = vec!["Documents/**".to_string()];
        let targets = apply_keep_list(vec![target], home, &patterns);

        assert_eq!(targets[0].risk, Risk::Keep);
    }

    #[test]
    fn keep_list_leaves_non_matching_targets_alone() {
        let home = Path::new("/home/tine");
        let target = fixture_target("/home/tine/.claude/cache", Risk::Safe);

        let patterns = vec!["Documents/**".to_string()];
        let targets = apply_keep_list(vec![target], home, &patterns);

        assert_eq!(targets[0].risk, Risk::Safe);
    }

    #[test]
    fn empty_keep_list_is_a_no_op() {
        let home = Path::new("/home/tine");
        let target = fixture_target("/home/tine/.claude/cache", Risk::Review);

        let targets = apply_keep_list(vec![target], home, &[]);

        assert_eq!(targets[0].risk, Risk::Review);
    }

    #[test]
    fn invalid_glob_pattern_skips_override_without_panicking() {
        let home = Path::new("/home/tine");
        let target = fixture_target("/home/tine/.claude/cache", Risk::Safe);

        let patterns = vec!["[".to_string()];
        let targets = apply_keep_list(vec![target], home, &patterns);

        assert_eq!(targets[0].risk, Risk::Safe);
    }
}
