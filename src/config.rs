//! Runtime configuration: database path, keyfile, clipboard TTL, dmenu argv.

use std::env;
use std::path::PathBuf;
use std::time::Duration;

use crate::dmenu::PasswordMode;

/// Default clipboard ownership lifetime.
pub const DEFAULT_CLIPBOARD_TTL_SECS: u64 = 45;
/// Maximum clipboard TTL (24h) - also avoids Instant overflow panics.
pub const MAX_CLIPBOARD_TTL_SECS: u64 = 86_400;

/// Env var for the KeePass database path.
pub const ENV_DB: &str = "KEYMENU_DB";
/// Env var for an optional keyfile path.
pub const ENV_KEYFILE: &str = "KEYMENU_KEYFILE";
/// Env var overriding the dmenu executable.
pub const ENV_DMENU: &str = "KEYMENU_DMENU";
/// Env var for clipboard TTL seconds.
pub const ENV_CLIPBOARD_TTL: &str = "KEYMENU_CLIPBOARD_TTL";
/// Env var for the dmenu password flag (e.g. `-P`). Empty disables auto-detect.
pub const ENV_DMENU_PASSWORD_FLAG: &str = "KEYMENU_DMENU_PASSWORD_FLAG";

#[derive(Debug, Clone)]
pub struct Config {
    pub db_path: PathBuf,
    pub keyfile: Option<PathBuf>,
    pub clipboard_ttl: Duration,
    pub dmenu_bin: String,
    pub password_mode: PasswordMode,
    /// Always prompt for a master password, even when a keyfile is configured.
    pub force_password: bool,
}

/// Resolve `$XDG_CONFIG_HOME`, or `$HOME/.config` when unset/empty.
pub fn xdg_config_home() -> Result<PathBuf, String> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Ok(PathBuf::from(xdg));
        }
    }
    let home = env::var_os("HOME")
        .ok_or_else(|| "HOME unset; cannot resolve XDG config home".to_string())?;
    Ok(PathBuf::from(home).join(".config"))
}

/// `$XDG_CONFIG_HOME/keymenu` (or `~/.config/keymenu`).
pub fn default_config_dir() -> Result<PathBuf, String> {
    Ok(xdg_config_home()?.join("keymenu"))
}

/// Default vault: `$XDG_CONFIG_HOME/keymenu/database.kdbx`
/// (or `~/.config/keymenu/database.kdbx` when `XDG_CONFIG_HOME` is unset).
pub fn default_db_path() -> Result<PathBuf, String> {
    Ok(default_config_dir()?.join("database.kdbx"))
}

/// Default keyfile: `$XDG_CONFIG_HOME/keymenu/keyfile.keyx`
/// (or `~/.config/keymenu/keyfile.keyx` when `XDG_CONFIG_HOME` is unset).
pub fn default_keyfile_path() -> Result<PathBuf, String> {
    Ok(default_config_dir()?.join("keyfile.keyx"))
}

fn clamp_ttl(secs: u64) -> u64 {
    secs.clamp(1, MAX_CLIPBOARD_TTL_SECS)
}

fn parse_ttl(raw: &str) -> Result<u64, String> {
    let v: u64 = raw
        .parse()
        .map_err(|_| format!("invalid TTL value: {raw}"))?;
    Ok(clamp_ttl(v))
}

impl Config {
    /// Parse argv after the program name. Returns `None` when `--help` / `-h` was requested.
    pub fn from_args(args: &[String]) -> Result<Option<Self>, String> {
        let mut db_path: Option<PathBuf> = None;
        let mut keyfile: Option<PathBuf> = match env::var_os(ENV_KEYFILE) {
            Some(p) if !p.is_empty() => Some(PathBuf::from(p)),
            _ => None,
        };
        let mut ttl_secs = match env::var(ENV_CLIPBOARD_TTL) {
            Ok(s) => parse_ttl(&s)?,
            Err(_) => DEFAULT_CLIPBOARD_TTL_SECS,
        };
        let mut dmenu_bin = env::var(ENV_DMENU).unwrap_or_else(|_| "dmenu".to_string());
        let mut password_flag: Option<String> = env::var(ENV_DMENU_PASSWORD_FLAG).ok();
        let mut allow_visible = false;
        let mut force_password = false;

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "-h" | "--help" => return Ok(None),
                "--db" => {
                    i += 1;
                    let p = args
                        .get(i)
                        .ok_or_else(|| "missing value for --db".to_string())?;
                    db_path = Some(PathBuf::from(p));
                }
                "--keyfile" => {
                    i += 1;
                    let p = args
                        .get(i)
                        .ok_or_else(|| "missing value for --keyfile".to_string())?;
                    keyfile = Some(PathBuf::from(p));
                }
                "--ttl" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| "missing value for --ttl".to_string())?;
                    ttl_secs = parse_ttl(v)?;
                }
                "--dmenu" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| "missing value for --dmenu".to_string())?;
                    dmenu_bin = v.clone();
                }
                "--password-flag" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| "missing value for --password-flag".to_string())?;
                    password_flag = Some(v.clone());
                }
                "--visible-password" => {
                    allow_visible = true;
                }
                "--force-password" => {
                    force_password = true;
                }
                other if other.starts_with('-') => {
                    return Err(format!("unknown option: {other}"));
                }
                other => {
                    return Err(format!("unexpected argument: {other}"));
                }
            }
            i += 1;
        }

        let db_path = match db_path.or_else(|| env::var_os(ENV_DB).map(PathBuf::from)) {
            Some(p) => p,
            None => default_db_path()?,
        };

        // Use the default keyfile path when present on disk (optional second factor).
        if keyfile.is_none() {
            let candidate = default_keyfile_path()?;
            if candidate.is_file() {
                keyfile = Some(candidate);
            }
        }

        Ok(Some(Config {
            db_path,
            keyfile,
            clipboard_ttl: Duration::from_secs(ttl_secs),
            dmenu_bin,
            password_mode: PasswordMode {
                flag: password_flag,
                allow_visible,
            },
            force_password,
        }))
    }
}

pub fn usage() -> &'static str {
    "\
keymenu - dmenu KeePass/KDBX password menu

USAGE:
  keymenu [OPTIONS]
  keymenu --db PATH [OPTIONS]
  KEYMENU_DB=PATH keymenu [OPTIONS]

OPTIONS:
  --db PATH                  Path to the database (default:
                             $XDG_CONFIG_HOME/keymenu/database.kdbx
                             or ~/.config/keymenu/database.kdbx if XDG unset;
                             or KEYMENU_DB)
  --keyfile PATH             Path to the keyfile (default:
                             $XDG_CONFIG_HOME/keymenu/keyfile.keyx
                             or ~/.config/keymenu/keyfile.keyx if XDG unset,
                             when that file exists; or KEYMENU_KEYFILE)
  --ttl SECS                 Clipboard TTL 1..86400 (default 45; KEYMENU_CLIPBOARD_TTL)
  --dmenu CMD                dmenu executable (default: dmenu; KEYMENU_DMENU)
  --password-flag FLAG       dmenu password flag (default: auto-detect -P;
                             KEYMENU_DMENU_PASSWORD_FLAG)
  --visible-password         Allow unmasked password entry if no -P mode
  --force-password           Always prompt for a master password, even with a keyfile
  -h, --help                 Show this help

ENTRY LIST:
  + Add entry       Create a new entry (title / user / password) and save
  <entry>           Select an entry, then choose an action (index-prefixed)

ACTIONS (after entry select; prompt shows username):
  Password | OTP? | <custom fields> | Attachments...? | Edit | Delete
  Entry list uses Group/Title paths; recycle-bin entries are hidden.

NOTES:
  With a keyfile, the master-password prompt is skipped unless --force-password.
  Master password prompts require dmenu -P (or --password-flag / --visible-password).
  KDBX3 -> KDBX4 upgrade asks for confirmation in dmenu before saving.
  Delete moves to the recycle bin when enabled; otherwise records deleted_objects.

WARNING - SAVING:
  Writes use keepass save_kdbx4 (experimental). Backup your vault before editing.
  Unparsed fields may be lost on rewrite.
"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_clamped_and_invalid_env_errors() {
        let cfg = Config::from_args(&[
            "--db".into(),
            "/tmp/x.kdbx".into(),
            "--ttl".into(),
            "999999999".into(),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            cfg.clipboard_ttl,
            Duration::from_secs(MAX_CLIPBOARD_TTL_SECS)
        );

        let err = Config::from_args(&[
            "--db".into(),
            "/tmp/x.kdbx".into(),
            "--ttl".into(),
            "abc".into(),
        ])
        .unwrap_err();
        assert!(err.contains("invalid TTL"));
    }

    #[test]
    fn flag_overrides_and_unknown() {
        let cfg = Config::from_args(&[
            "--db".into(),
            "/tmp/x.kdbx".into(),
            "--visible-password".into(),
            "--force-password".into(),
            "--password-flag".into(),
            "-P".into(),
        ])
        .unwrap()
        .unwrap();
        assert!(cfg.password_mode.allow_visible);
        assert!(cfg.force_password);
        assert_eq!(cfg.password_mode.flag.as_deref(), Some("-P"));

        assert!(
            Config::from_args(&["--db".into(), "/tmp/x.kdbx".into(), "--nope".into()]).is_err()
        );
    }

    #[test]
    fn default_paths_use_xdg_config_home() {
        let prev_db = env::var_os(ENV_DB);
        let prev_kf = env::var_os(ENV_KEYFILE);
        let prev_xdg = env::var_os("XDG_CONFIG_HOME");
        env::remove_var(ENV_DB);
        env::remove_var(ENV_KEYFILE);

        let tmp = std::env::temp_dir().join(format!(
            "keymenu-xdg-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("keymenu")).unwrap();
        env::set_var("XDG_CONFIG_HOME", &tmp);

        let cfg = Config::from_args(&[]).unwrap().unwrap();
        assert_eq!(cfg.db_path, tmp.join("keymenu").join("database.kdbx"));
        assert!(cfg.keyfile.is_none(), "missing default keyfile stays optional");

        let kf = tmp.join("keymenu").join("keyfile.keyx");
        std::fs::write(&kf, b"dummy").unwrap();
        let cfg2 = Config::from_args(&[]).unwrap().unwrap();
        assert_eq!(cfg2.keyfile.as_deref(), Some(kf.as_path()));

        let _ = std::fs::remove_dir_all(&tmp);
        restore_env("XDG_CONFIG_HOME", prev_xdg);
        restore_env(ENV_DB, prev_db);
        restore_env(ENV_KEYFILE, prev_kf);
    }

    #[test]
    fn default_paths_fall_back_to_home_config() {
        let prev_xdg = env::var_os("XDG_CONFIG_HOME");
        env::remove_var("XDG_CONFIG_HOME");
        let home = PathBuf::from(env::var_os("HOME").expect("HOME"));
        let expected_db = home.join(".config").join("keymenu").join("database.kdbx");
        let expected_kf = home.join(".config").join("keymenu").join("keyfile.keyx");
        assert_eq!(default_db_path().unwrap(), expected_db);
        assert_eq!(default_keyfile_path().unwrap(), expected_kf);
        restore_env("XDG_CONFIG_HOME", prev_xdg);
    }

    fn restore_env(key: &str, prev: Option<std::ffi::OsString>) {
        match prev {
            Some(v) => env::set_var(key, v),
            None => env::remove_var(key),
        }
    }
}
