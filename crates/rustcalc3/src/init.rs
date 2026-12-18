//! Writing the RC file and the config file from their templates (spec §5.1 `--init`, §5.3).

use std::path::{Path, PathBuf};

/// What `--init` does with a file that exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Leave it as it is.
    Missing,
    /// Replace it with the template, keeping the old file as `NAME.bak`.
    Overwrite,
}

/// What happened to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Written {
    Created,
    /// It exists, and `Missing` left it alone.
    Exists,
    /// It already holds the template: nothing was written, and no backup made.
    Unchanged,
    /// It was replaced; the old file is at this path.
    Replaced(PathBuf),
}

/// Writes `template` to `path` as `mode` says, creating its folder if needed.
pub(crate) fn write(path: &Path, template: &str, mode: Mode) -> std::io::Result<Written> {
    if path.exists() {
        if mode == Mode::Missing {
            return Ok(Written::Exists);
        }
        if std::fs::read(path).is_ok_and(|old| old == template.as_bytes()) {
            return Ok(Written::Unchanged);
        }
        let mut backup = path.as_os_str().to_owned();
        backup.push(".bak");
        let backup = PathBuf::from(backup);
        // An older backup is replaced: the newest edits are the ones worth keeping.
        std::fs::rename(path, &backup)?;
        std::fs::write(path, template)?;
        return Ok(Written::Replaced(backup));
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, template)?;
    Ok(Written::Created)
}

/// The line `--init` prints for one file.
fn report(path: &Path, written: &Written) -> String {
    let path = path.display();
    match written {
        Written::Created => format!("created {path}"),
        Written::Exists => format!("exists {path}"),
        Written::Unchanged => format!("unchanged {path}"),
        Written::Replaced(backup) => {
            format!("replaced {path} (old file: {})", backup.display())
        }
    }
}

/// The files `--init` writes: the RC file (after `--rc` and `RUSTCALC3_RC`) and the config file.
fn files(rc_option: Option<&PathBuf>) -> Vec<(&'static str, Option<PathBuf>, &'static str)> {
    vec![
        (
            "RC file",
            crate::rc::path(rc_option).map(|rc| rc.path),
            crate::rc::TEMPLATE,
        ),
        (
            "config file",
            crate::config::path(),
            crate::config::TEMPLATE,
        ),
    ]
}

/// `--init[=overwrite]`: writes both files, one line each on stdout. Returns the exit code: 2 if
/// a file could not be written or has no location, else 0.
pub(crate) fn run(rc_option: Option<&PathBuf>, mode: Mode) -> u8 {
    let mut code = 0;
    for (what, path, template) in files(rc_option) {
        let Some(path) = path else {
            eprintln!("error: no location for the {what} was found");
            code = 2;
            continue;
        };
        match write(&path, template, mode) {
            Ok(written) => println!("{}", report(&path, &written)),
            Err(e) => {
                eprintln!("error: cannot write {what} {}: {e}", path.display());
                code = 2;
            }
        }
    }
    code
}

/// On the REPL's first start, when the config folder does not exist yet, writes both files at
/// their default places (spec §5.3). Returns the lines to show. Errors are ignored: a system
/// where the folder cannot be made (a read-only home) starts as before, without a warning on
/// every start.
pub(crate) fn first_start() -> Vec<String> {
    let Some(dir) = crate::rc::config_dir() else {
        return Vec::new();
    };
    created_in(&dir)
}

fn created_in(dir: &Path) -> Vec<String> {
    if dir.exists() {
        return Vec::new();
    }
    [
        ("RC file", dir.join("rc"), crate::rc::TEMPLATE),
        (
            "config file",
            dir.join("config.toml"),
            crate::config::TEMPLATE,
        ),
    ]
    .into_iter()
    .filter_map(|(what, path, template)| {
        matches!(write(&path, template, Mode::Missing), Ok(Written::Created))
            .then(|| format!("created {what} {}", path.display()))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rustcalc3-init-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn write_modes() {
        let dir = temp();
        let path = dir.join("sub").join("rc");
        assert_eq!(write(&path, "a", Mode::Missing).unwrap(), Written::Created);
        assert_eq!(write(&path, "b", Mode::Missing).unwrap(), Written::Exists);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a");
        // The same text: nothing written, no backup.
        assert_eq!(
            write(&path, "a", Mode::Overwrite).unwrap(),
            Written::Unchanged
        );
        assert!(!dir.join("sub").join("rc.bak").exists());
        // Different text: the old file is kept as a backup, and an older backup replaced.
        let backup = dir.join("sub").join("rc.bak");
        assert_eq!(
            write(&path, "b", Mode::Overwrite).unwrap(),
            Written::Replaced(backup.clone())
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "a");
        write(&path, "c", Mode::Overwrite).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "b");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn first_start_only_without_the_folder() {
        let dir = temp().join("rustcalc3");
        let lines = created_in(&dir);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("created RC file "), "{lines:?}");
        assert!(dir.join("rc").exists() && dir.join("config.toml").exists());
        // The folder exists now: a deleted file is not made again.
        std::fs::remove_file(dir.join("rc")).unwrap();
        assert_eq!(created_in(&dir), Vec::<String>::new());
        assert!(!dir.join("rc").exists());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
