//! Colour themes (spec §5.7, §5.10).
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
    BracketMatch,
    Heading,
}

/// Each part and its key in a theme file.
const PARTS: [(Part, &str); 20] = [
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
    (Part::BracketMatch, "bracket_match"),
    (Part::Heading, "heading"),
];

/// The part with this key in a theme file, such as `keyword`.
pub(crate) fn part_named(name: &str) -> Option<Part> {
    PARTS
        .iter()
        .find(|(_, key)| *key == name)
        .map(|(part, _)| *part)
}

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

// The built-in themes as styles, so they need no parsing at start (`STYLES`).
include!("themes/built_in.rs");

/// The names of the built-in themes, for messages and help.
pub(crate) fn built_in_names() -> Vec<&'static str> {
    BUILT_IN.iter().map(|(name, _)| *name).collect()
}

pub(crate) const RESET: &str = "\x1b[0m";

/// A style for each part: the escape sequence that starts it, or empty for plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Theme {
    styles: [String; PARTS.len()],
}

static DEFAULT: LazyLock<Theme> = LazyLock::new(|| Theme::built_in(0));

impl Theme {
    /// No styles: what every part looks like with colour off.
    pub(crate) fn plain() -> Self {
        Self {
            styles: Default::default(),
        }
    }

    /// The built-in theme at `index` in `BUILT_IN`, from its styles in `STYLES`.
    fn built_in(index: usize) -> Self {
        Self {
            styles: STYLES[index].map(str::to_owned),
        }
    }

    /// The built-in `default` theme.
    pub(crate) fn default_theme() -> &'static Self {
        &DEFAULT
    }

    /// The escape sequence that starts the style of `part`; empty for plain text.
    pub(crate) fn style(&self, part: Part) -> &str {
        &self.styles[part as usize]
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
        let table: toml::Table =
            toml::from_str(text).map_err(|e| crate::config::toml_error(&e, text))?;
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

/// The escape sequence for a style such as `bold red`, `#ff8800 on black`, `208` or `none`.
pub(crate) fn sgr(style: &str) -> Result<String, String> {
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

fn themes_dir() -> Option<PathBuf> {
    Some(crate::rc::config_dir()?.join("themes"))
}

/// Where a theme comes from: a file, or a built-in theme.
enum Source {
    File(PathBuf),
    /// The index in `BUILT_IN`.
    BuiltIn(usize),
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
        .position(|(n, _)| *n == name)
        .map(Source::BuiltIn)
}

/// The text of a theme, and the name to use in messages.
fn read(name: &str) -> Result<(String, String), String> {
    match find(name) {
        Some(Source::File(path)) => read_file(&path),
        Some(Source::BuiltIn(index)) => Ok((BUILT_IN[index].1.to_owned(), format!("theme {name}"))),
        None => Err(unknown(name)),
    }
}

fn read_file(path: &Path) -> Result<(String, String), String> {
    std::fs::read_to_string(path)
        .map(|text| (text, path.display().to_string()))
        .map_err(|e| format!("cannot read theme {}: {e}", path.display()))
}

fn unknown(name: &str) -> String {
    format!(
        "unknown theme `{name}`; the built-in themes are {}, and your own go in {}",
        built_in_names().join(", "),
        themes_dir().map_or_else(
            || "the themes folder".to_owned(),
            |d| d.display().to_string()
        )
    )
}

/// The theme called `name`, and its warnings with the name to show them with. A built-in
/// theme comes from `STYLES`, without parsing; it has no warnings (a test checks that).
fn named(name: &str) -> Result<(Theme, Vec<String>), String> {
    let (text, label) = match find(name) {
        Some(Source::BuiltIn(index)) => return Ok((Theme::built_in(index), Vec::new())),
        Some(Source::File(path)) => read_file(&path)?,
        None => return Err(unknown(name)),
    };
    let (theme, warnings) =
        Theme::parse(&text, Theme::default_theme()).map_err(|e| format!("{label}: {e}"))?;
    Ok((
        theme,
        warnings
            .into_iter()
            .map(|w| format!("{label}: {w}"))
            .collect(),
    ))
}

/// The theme to use (spec §5.10): `--theme`, else `configured` (the config file's `theme`), else
/// `default`. Problems with the configured theme are warnings, written to `warn`; a `--theme`
/// that cannot be used is an error (exit code 2).
pub(crate) fn load(
    option: Option<&str>,
    configured: Option<&str>,
    warn: &mut dyn FnMut(String),
) -> Result<Theme, String> {
    if let Some(name) = option {
        let (theme, warnings) = named(name)?;
        warnings.into_iter().for_each(&mut *warn);
        return Ok(theme);
    }
    let Some(name) = configured else {
        return Ok(Theme::default_theme().clone());
    };
    Ok(match named(name) {
        Ok((theme, warnings)) => {
            warnings.into_iter().for_each(&mut *warn);
            theme
        }
        Err(e) => {
            warn(format!("{e}; using the default theme"));
            Theme::default_theme().clone()
        }
    })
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

    /// `themes/built_in.rs` as the theme files give it.
    fn built_in_source() -> String {
        use std::fmt::Write as _;
        let mut s = String::from(
            "// Generated from the built-in theme files by the test `built_in_styles_are_up_to_date`.\n\
             // After changing a theme file, run:\n\
             //     UPDATE_THEMES=1 cargo test -p rustcalc3 built_in_styles\n\
             \n\
             /// The styles of each built-in theme, in the order of `BUILT_IN` and of `PARTS`.\n\
             const STYLES: [[&str; PARTS.len()]; BUILT_IN.len()] = [\n",
        );
        for (name, text) in BUILT_IN {
            let (theme, _) = Theme::parse(text, &Theme::plain()).unwrap();
            writeln!(s, "    // {name}\n    [").unwrap();
            for style in &theme.styles {
                writeln!(s, "        {style:?},").unwrap();
            }
            s += "    ],\n";
        }
        s + "];\n"
    }

    /// Loading a built-in theme by name gives what parsing its file did.
    #[test]
    fn built_in_themes_load_as_parsed() {
        for (name, text) in BUILT_IN {
            let (parsed, _) = Theme::parse(text, &Theme::plain()).unwrap();
            assert_eq!(named(name).unwrap(), (parsed, Vec::new()), "{name}");
        }
        assert_eq!(Theme::default_theme(), &named("default").unwrap().0);
    }

    #[test]
    fn built_in_styles_are_up_to_date() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/themes/built_in.rs");
        let expected = built_in_source();
        if std::env::var_os("UPDATE_THEMES").is_some() {
            std::fs::write(&path, &expected).unwrap();
        }
        // Git may check the file out with CRLF line endings (on Windows).
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n")
                == expected,
            "{} is out of date: run UPDATE_THEMES=1 cargo test -p rustcalc3 built_in_styles",
            path.display()
        );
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
