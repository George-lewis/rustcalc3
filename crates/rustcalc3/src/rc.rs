//! The RC file (spec §5.5) and the default file locations (§5.9).

use directories::ProjectDirs;
use std::path::PathBuf;

const TEMPLATE: &str = "\
// rustcalc3 RC file. These statements run before every session: interactive, script and
// one-shot. A statement that succeeds prints nothing; an error is reported as rc:LINE: and
// the next statement runs. Start rustcalc3 with --no-rc to skip this file.
//
// Examples (remove the // to use them):
// $g = 9.80665              // standard gravity
// #fall $t = $g $t^2 / 2    // distance fallen in $t seconds
// :set precision 12
// :set show_inputs off      // do not list the values a result used
";

fn dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("", "", "rustcalc3")
}

/// `$VAR/rustcalc3`, if the XDG variable `var` is set to an absolute path. It is used on every
/// system, so that a user (or a test) who sets it gets the same layout on macOS and Windows as
/// on Linux (spec §5.9). A relative value is ignored, as the XDG specification says.
fn xdg(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("rustcalc3"))
}

/// The config folder: `$XDG_CONFIG_HOME/rustcalc3`, or the system's (`~/.config/rustcalc3`,
/// `~/Library/Application Support/rustcalc3`, `%APPDATA%\rustcalc3\config`).
pub(crate) fn config_dir() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME").or_else(|| Some(dirs()?.config_dir().to_path_buf()))
}

/// The state folder, for the history: `$XDG_STATE_HOME/rustcalc3`, or the system's.
fn state_dir() -> Option<PathBuf> {
    xdg("XDG_STATE_HOME").or_else(|| {
        let dirs = dirs()?;
        Some(
            dirs.state_dir()
                .unwrap_or_else(|| dirs.data_local_dir())
                .to_path_buf(),
        )
    })
}

/// The history file: `$XDG_STATE_HOME/rustcalc3/history`, or the platform equivalent.
pub(crate) fn history_path() -> Option<PathBuf> {
    Some(state_dir()?.join("history"))
}

/// Where the RC file is, and whether it was named (`--rc`, `RUSTCALC3_RC`) or is the default.
#[derive(Debug)]
pub(crate) struct RcPath {
    pub path: PathBuf,
    pub named: bool,
}

pub(crate) fn path(option: Option<&PathBuf>) -> Option<RcPath> {
    if let Some(path) = option {
        return Some(RcPath {
            path: path.clone(),
            named: true,
        });
    }
    if let Some(path) = std::env::var_os("RUSTCALC3_RC").filter(|p| !p.is_empty()) {
        return Some(RcPath {
            path: path.into(),
            named: true,
        });
    }
    Some(RcPath {
        path: config_dir()?.join("rc"),
        named: false,
    })
}

/// The RC file's text. A missing default file gives `None`; a named file that cannot be read
/// is an error (spec §5.5).
pub(crate) fn read(option: Option<&PathBuf>) -> Result<Option<String>, String> {
    let Some(rc) = path(option) else {
        return Ok(None);
    };
    match std::fs::read_to_string(&rc.path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !rc.named => Ok(None),
        Err(e) => Err(format!("cannot read RC file {}: {e}", rc.path.display())),
    }
}

/// `--init-rc`: writes the template, unless the file exists. Returns the exit code.
pub(crate) fn init(option: Option<&PathBuf>) -> u8 {
    let Some(rc) = path(option) else {
        eprintln!("error: no location for the RC file was found; use --rc FILE");
        return 2;
    };
    let path = rc.path;
    if path.exists() {
        eprintln!(
            "error: RC file {} already exists; it was not changed",
            path.display()
        );
        return 2;
    }
    let written = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => std::fs::create_dir_all(dir),
        _ => Ok(()),
    }
    .and_then(|()| std::fs::write(&path, TEMPLATE));
    match written {
        Ok(()) => {
            println!("{}", path.display());
            0
        }
        Err(e) => {
            eprintln!("error: cannot write RC file {}: {e}", path.display());
            2
        }
    }
}
