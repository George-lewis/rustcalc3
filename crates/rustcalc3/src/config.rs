//! The config file: settings of the program itself (spec §5.10).

use std::path::PathBuf;

/// The settings in the config file. A key that is not set is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfigFile {
    pub theme: Option<String>,
    pub prompt: Option<String>,
    pub continuation_prompt: Option<String>,
}

/// The config file: `config.toml` in the config folder.
pub(crate) fn path() -> Option<PathBuf> {
    Some(crate::rc::dirs()?.config_dir().join("config.toml"))
}

/// Reads the config file. A missing file sets nothing. Problems are warnings, written to `warn`;
/// a key with a problem is left unset.
pub(crate) fn read(warn: &mut dyn FnMut(String)) -> ConfigFile {
    let Some(path) = path() else {
        return ConfigFile::default();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ConfigFile::default(),
        Err(e) => {
            warn(format!("cannot read {}: {e}", path.display()));
            return ConfigFile::default();
        }
    };
    parse(&text, &path.display().to_string(), warn)
}

fn parse(text: &str, label: &str, warn: &mut dyn FnMut(String)) -> ConfigFile {
    let table: toml::Table = match toml::from_str(text) {
        Ok(table) => table,
        Err(e) => {
            warn(format!("{label}: {}", toml_error(&e, text)));
            return ConfigFile::default();
        }
    };
    let mut config = ConfigFile::default();
    for (key, value) in &table {
        let slot = match key.as_str() {
            "theme" => &mut config.theme,
            "prompt" => &mut config.prompt,
            "continuation_prompt" => &mut config.continuation_prompt,
            _ => {
                warn(format!("{label}: unknown setting `{key}`"));
                continue;
            }
        };
        match value.as_str() {
            Some(text) => *slot = Some(text.to_owned()),
            None => warn(format!("{label}: `{key}` must be a string")),
        }
    }
    config
}

/// A TOML syntax error on one line: `line 3: invalid array`.
pub(crate) fn toml_error(e: &toml::de::Error, text: &str) -> String {
    let message = e
        .message()
        .lines()
        .next()
        .unwrap_or("")
        .trim_end_matches('.');
    match e.span() {
        Some(span) => {
            let line = text[..span.start.min(text.len())].matches('\n').count() + 1;
            format!("line {line}: {message}")
        }
        None => message.to_owned(),
    }
}

const TEMPLATE: &str = "\
# rustcalc3 configuration: settings of the terminal program. Calculator statements and
# :set settings go in the RC file instead, next to this file.

# The colour theme: a built-in theme (default, mono, catppuccin-latte, catppuccin-frappe,
# catppuccin-macchiato, catppuccin-mocha), or the name of a file in the themes folder next
# to this file, without .toml. To make your own theme, start from a copy of a built-in one:
#
#   rustcalc3 --dump-theme > themes/mine.toml
#
# then edit it and set theme = \"mine\". --theme NAME tries a theme for one run.
# theme = \"default\"

# The prompts of the interactive mode: `prompt`, and `continuation_prompt` while a { block
# is open. In braces:
#   {time} {date}           the local time and date; {time:%H:%M} takes a strftime format
#   {n}                     the number of the next statement; @N is its result
#   {ans}                   the last result, in at most 5 columns; {ans:12} sets the width,
#                           {ans:0} shows all of it
#   {status}                ✗ after an error, otherwise nothing; {status:ERR } sets the text
#   {precision} {display} {base} {units} {compare}    the settings
#   {vars} {funcs}          how many variables and functions are defined
#   {depth}                 how many blocks are open
#   {bold green}, {#cba6f7}, {dim}   a style, in the words of a theme file
#   {@keyword}, {@result}   the style that the theme gives a part
#   {reset}                 back to plain text; {{ and }} are braces
#
# The defaults:
# prompt = \"{@paren}{time} [{@number}{n}{@paren}]{reset} {@error}{status}{reset}{@result}{ans}{reset} {@keyword}❯{reset} \"
# continuation_prompt = \"{@paren}{depth}...{reset} {@keyword}❯{reset} \"
";

/// `--init-config`: writes a commented config file, unless it exists. Returns the exit code.
pub(crate) fn init() -> u8 {
    let Some(path) = path() else {
        eprintln!("error: no location for the config file was found");
        return 2;
    };
    if path.exists() {
        eprintln!(
            "error: config file {} already exists; it was not changed",
            path.display()
        );
        return 2;
    }
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, TEMPLATE));
    match written {
        Ok(()) => {
            println!("{}", path.display());
            0
        }
        Err(e) => {
            eprintln!("error: cannot write config file {}: {e}", path.display());
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_warnings() {
        let mut warnings = Vec::new();
        let config = parse(
            "theme = \"mono\"\nprompt = \"> \"\ncolour = 1\ncontinuation_prompt = 3\n",
            "c",
            &mut |w| warnings.push(w),
        );
        assert_eq!(
            config,
            ConfigFile {
                theme: Some("mono".into()),
                prompt: Some("> ".into()),
                continuation_prompt: None,
            }
        );
        assert_eq!(
            warnings,
            [
                "c: unknown setting `colour`",
                "c: `continuation_prompt` must be a string"
            ]
        );
    }
}
