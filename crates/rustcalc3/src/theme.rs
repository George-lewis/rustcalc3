//! Colour themes and the config file (spec §5.7, §5.10).
//!
//! A theme is a TOML file with one style per part of the output. Themes are found in the
//! `themes` folder next to the config file, then among the built-in themes.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// A part of the output that has its own style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Number,
    Operator,
    Function,
    UserFunction,
    UserFunctionSigil,
    Variable,
    VariableSigil,
    Constant,
    Unit,
    Keyword,
    Paren,
    Punctuation,
    Definition,
    Result,
    Command,
    Error,
    Caret,
    Hint,
}

/// Each part and its key in a theme file.
const PARTS: [(Part, &str); 18] = [
    (Part::Number, "number"),
    (Part::Operator, "operator"),
    (Part::Function, "function"),
    (Part::UserFunction, "user_function"),
    (Part::UserFunctionSigil, "user_function_sigil"),
    (Part::Variable, "variable"),
    (Part::VariableSigil, "variable_sigil"),
    (Part::Constant, "constant"),
    (Part::Unit, "unit"),
    (Part::Keyword, "keyword"),
    (Part::Paren, "paren"),
    (Part::Punctuation, "punctuation"),
    (Part::Definition, "definition"),
    (Part::Result, "result"),
    (Part::Command, "command"),
    (Part::Error, "error"),
    (Part::Caret, "caret"),
    (Part::Hint, "hint"),
];

/// The built-in themes, as the files that `--dump-theme` prints.
const BUILT_IN: [(&str, &str); 6] = [
    ("default", include_str!("themes/default.toml")),
    ("mono", include_str!("themes/mono.toml")),
    (
        "catppuccin-latte",
        include_str!("themes/catppuccin-latte.toml"),
    ),
    (
        "catppuccin-frappe",
        include_str!("themes/catppuccin-frappe.toml"),
    ),
    (
        "catppuccin-macchiato",
        include_str!("themes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("themes/catppuccin-mocha.toml"),
    ),
];

/// The names of the built-in themes, for messages and help.
pub(crate) fn built_in_names() -> Vec<&'static str> {
    BUILT_IN.iter().map(|(name, _)| *name).collect()
}

const RESET: &str = "\x1b[0m";

/// A style for each part: the escape sequence that starts it, or empty for plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Theme {
    styles: [String; PARTS.len()],
}

static DEFAULT: LazyLock<Theme> = LazyLock::new(|| {
    let plain = Theme {
        styles: Default::default(),
    };
    // The built-in theme is checked by a test, so it always parses.
    Theme::parse(BUILT_IN[0].1, &plain).map_or(plain, |(theme, _)| theme)
});

impl Theme {
    /// The built-in `default` theme.
    pub(crate) fn default_theme() -> &'static Self {
        &DEFAULT
    }

    /// `text` in the style of `part`.
    pub(crate) fn paint(&self, part: Part, text: &str) -> String {
        let style = &self.styles[part as usize];
        if text.is_empty() || style.is_empty() {
            text.to_owned()
        } else {
            format!("{style}{text}{RESET}")
        }
    }

    /// Reads a theme file. Parts it does not set keep their style in `base`. Returns the theme
    /// and a warning for each key or style that was not understood; a file that is not TOML
    /// is an error.
    fn parse(text: &str, base: &Self) -> Result<(Self, Vec<String>), String> {
        let table: toml::Table = toml::from_str(text).map_err(|e| toml_error(&e, text))?;
        let mut theme = base.clone();
        let mut warnings = Vec::new();
        for (key, value) in &table {
            let Some(&(part, _)) = PARTS.iter().find(|(_, name)| name == key) else {
                warnings.push(format!("unknown part `{key}`"));
                continue;
            };
            let Some(style) = value.as_str() else {
                warnings.push(format!("`{key}` must be a string, such as \"bold red\""));
                continue;
            };
            match sgr(style) {
                Ok(sequence) => theme.styles[part as usize] = sequence,
                Err(e) => warnings.push(format!("`{key}`: {e}")),
            }
        }
        Ok((theme, warnings))
    }
}

/// A TOML syntax error on one line: `line 3: invalid array`.
fn toml_error(e: &toml::de::Error, text: &str) -> String {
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

/// The escape sequence for a style such as `bold red`, `#ff8800 on black`, `208` or `none`.
fn sgr(style: &str) -> Result<String, String> {
    let mut codes: Vec<String> = Vec::new();
    let mut words = style.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "none" => {}
            "bold" => codes.push("1".into()),
            "dim" => codes.push("2".into()),
            "italic" => codes.push("3".into()),
            "underline" => codes.push("4".into()),
            "on" => {
                let colour = words
                    .next()
                    .ok_or_else(|| "`on` needs a colour after it".to_owned())?;
                codes.push(colour_code(colour, true)?);
            }
            colour => codes.push(colour_code(colour, false)?),
        }
    }
    Ok(if codes.is_empty() {
        String::new()
    } else {
        format!("\x1b[{}m", codes.join(";"))
    })
}

const COLOURS: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

/// A colour name (`red`, `bright_red`), `#rrggbb` or a 256-colour number, as a foreground or
/// background code.
fn colour_code(word: &str, background: bool) -> Result<String, String> {
    let (base, extended) = if background { (40, 48) } else { (30, 38) };
    if let Some(i) = COLOURS.iter().position(|c| *c == word) {
        return Ok((base + i).to_string());
    }
    if let Some(i) = word
        .strip_prefix("bright_")
        .and_then(|name| COLOURS.iter().position(|c| *c == name))
    {
        return Ok((base + 60 + i).to_string());
    }
    if let Some(hex) = word.strip_prefix('#')
        && hex.len() == 6
        && let Ok(rgb) = u32::from_str_radix(hex, 16)
    {
        let (r, g, b) = (rgb >> 16, (rgb >> 8) & 0xff, rgb & 0xff);
        return Ok(format!("{extended};2;{r};{g};{b}"));
    }
    if let Ok(n) = word.parse::<u8>() {
        return Ok(format!("{extended};5;{n}"));
    }
    Err(format!(
        "unknown style `{word}`; use bold, dim, italic, underline, a colour such as red or \
         bright_red, #rrggbb, or a number 0-255, and `on` before a background colour"
    ))
}

/// The config file: `config.toml` in the config folder.
pub(crate) fn config_path() -> Option<PathBuf> {
    Some(crate::rc::dirs()?.config_dir().join("config.toml"))
}

fn themes_dir() -> Option<PathBuf> {
    Some(crate::rc::dirs()?.config_dir().join("themes"))
}

/// Where a theme comes from: a file, or a built-in theme's text.
enum Source {
    File(PathBuf),
    BuiltIn(&'static str),
}

/// Finds a theme by name: a path if it contains `/` or ends with `.toml`, otherwise
/// `themes/NAME.toml` in the config folder, then a built-in theme.
fn find(name: &str) -> Option<Source> {
    if name.contains(['/', '\\']) || Path::new(name).extension().is_some_and(|e| e == "toml") {
        return Some(Source::File(PathBuf::from(name)));
    }
    if let Some(path) = themes_dir().map(|dir| dir.join(format!("{name}.toml")))
        && path.is_file()
    {
        return Some(Source::File(path));
    }
    BUILT_IN
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, text)| Source::BuiltIn(text))
}

/// The text of a theme, and the name to use in messages.
fn read(name: &str) -> Result<(String, String), String> {
    let names = built_in_names();
    match find(name) {
        Some(Source::File(path)) => std::fs::read_to_string(&path)
            .map(|text| (text, path.display().to_string()))
            .map_err(|e| format!("cannot read theme {}: {e}", path.display())),
        Some(Source::BuiltIn(text)) => Ok((text.to_owned(), format!("theme {name}"))),
        None => Err(format!(
            "unknown theme `{name}`; the built-in themes are {}, and your own go in {}",
            names.join(", "),
            themes_dir().map_or_else(
                || "the themes folder".to_owned(),
                |d| d.display().to_string()
            )
        )),
    }
}

/// The theme to use (spec §5.10): `--theme`, else the config file's `theme`, else `default`.
/// Problems with the config file or its theme are warnings, written to `warn`; a `--theme`
/// that cannot be used is an error (exit code 2).
pub(crate) fn load(option: Option<&str>, warn: &mut dyn FnMut(String)) -> Result<Theme, String> {
    let default = Theme::default_theme();
    if let Some(name) = option {
        let (text, label) = read(name)?;
        let (theme, warnings) =
            Theme::parse(&text, default).map_err(|e| format!("{label}: {e}"))?;
        for w in warnings {
            warn(format!("{label}: {w}"));
        }
        return Ok(theme);
    }
    let Some(name) = config_theme(warn) else {
        return Ok(default.clone());
    };
    let theme = read(&name).and_then(|(text, label)| {
        let (theme, warnings) =
            Theme::parse(&text, default).map_err(|e| format!("{label}: {e}"))?;
        for w in warnings {
            warn(format!("{label}: {w}"));
        }
        Ok(theme)
    });
    Ok(theme.unwrap_or_else(|e| {
        warn(format!("{e}; using the default theme"));
        default.clone()
    }))
}

/// The `theme` named in the config file, if any. A missing file is not a problem.
fn config_theme(warn: &mut dyn FnMut(String)) -> Option<String> {
    let path = config_path()?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            warn(format!("cannot read {}: {e}", path.display()));
            return None;
        }
    };
    let label = path.display();
    let table: toml::Table = match toml::from_str(&text) {
        Ok(table) => table,
        Err(e) => {
            warn(format!("{label}: {}", toml_error(&e, &text)));
            return None;
        }
    };
    let mut theme = None;
    for (key, value) in &table {
        match (key.as_str(), value.as_str()) {
            ("theme", Some(name)) => theme = Some(name.to_owned()),
            ("theme", None) => warn(format!("{label}: `theme` must be a string")),
            _ => warn(format!("{label}: unknown setting `{key}`")),
        }
    }
    theme
}

/// `--dump-theme`: prints a theme file. Returns the exit code.
pub(crate) fn dump(name: &str) -> u8 {
    match read(name) {
        Ok((text, _)) => {
            print!("{text}");
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    }
}

const CONFIG_TEMPLATE: &str = "\
# rustcalc3 configuration: settings of the terminal program. Calculator statements and
# :set settings go in the RC file instead, next to this file.

# The colour theme: a built-in theme (default, mono, catppuccin-latte, catppuccin-frappe,
# catppuccin-macchiato, catppuccin-mocha), or the name of a file in the themes folder next
# to this file, without .toml. To make your own theme, start from a
# copy of a built-in one:
#
#   rustcalc3 --dump-theme > themes/mine.toml
#
# then edit it and set theme = \"mine\". --theme NAME tries a theme for one run.
# theme = \"default\"
";

/// `--init-config`: writes a commented config file, unless it exists. Returns the exit code.
pub(crate) fn init_config() -> u8 {
    let Some(path) = config_path() else {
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
        .and_then(|()| std::fs::write(&path, CONFIG_TEMPLATE));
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
    fn built_in_themes_parse_and_set_every_part() {
        for (name, text) in BUILT_IN {
            let table: toml::Table = toml::from_str(text).unwrap();
            for (_, key) in PARTS {
                assert!(table.contains_key(key), "{name} does not set {key}");
            }
            let (_, warnings) = Theme::parse(text, Theme::default_theme()).unwrap();
            assert_eq!(warnings, Vec::<String>::new(), "{name}");
        }
    }

    #[test]
    fn styles() {
        assert_eq!(sgr("bold red").unwrap(), "\x1b[1;31m");
        assert_eq!(sgr("none").unwrap(), "");
        assert_eq!(sgr("").unwrap(), "");
        assert_eq!(sgr("bright_cyan on blue").unwrap(), "\x1b[96;44m");
        assert_eq!(sgr("#ff8800").unwrap(), "\x1b[38;2;255;136;0m");
        assert_eq!(
            sgr("underline 208 on 17").unwrap(),
            "\x1b[4;38;5;208;48;5;17m"
        );
        assert!(
            sgr("blurple")
                .unwrap_err()
                .contains("unknown style `blurple`")
        );
        assert!(sgr("red on").is_err());
    }

    #[test]
    fn a_theme_sets_only_what_it_names() {
        let base = Theme::default_theme();
        let (theme, warnings) = Theme::parse(
            "result = \"bold cyan\"\nbogus = \"red\"\nparen = 5\nhint = \"x\"",
            base,
        )
        .unwrap();
        assert_eq!(theme.paint(Part::Result, "1"), "\x1b[1;36m1\x1b[0m");
        assert_eq!(theme.paint(Part::Error, "e"), base.paint(Part::Error, "e"));
        assert_eq!(theme.paint(Part::Paren, "("), base.paint(Part::Paren, "("));
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(Theme::parse("result = ", base).is_err());
    }
}
