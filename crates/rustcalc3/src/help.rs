//! The text of `:help` (spec §3.9), in rows that the painter can colour. The core only reports
//! that `:help` was asked for. The results of the examples are computed when help is shown, so
//! they always match what the calculator does.

use rustcalc3_core::{Config, Outcome, Session};

/// What a row's second column is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    /// An example: the input, and the value it gives in a new session.
    Example,
    /// Syntax: a pattern of input, and what it means.
    Syntax,
    /// A command: the command line, and what it does.
    Command,
}

/// One line of help: input in the first column, text in the second.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HelpRow {
    pub(crate) kind: RowKind,
    /// Input, as a user would type it.
    pub(crate) input: String,
    /// The value of an example (empty for a definition), or a description.
    pub(crate) text: String,
}

/// A titled group of rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HelpSection {
    pub(crate) title: String,
    pub(crate) rows: Vec<HelpRow>,
}

/// The whole help text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Help {
    pub(crate) intro: String,
    pub(crate) sections: Vec<HelpSection>,
    /// The closing line.
    pub(crate) outro: String,
}

const EXAMPLES: &[&str] = &[
    "2 + 3 * 4",
    "1/3 + 1/6",
    "sqrt 8",
    "sin(pi/6)",
    "100 km/h to m/s",
    "20 degC to degF",
    "255 to hex",
    "$r = 2",
    "pi $r^2",
    "#hyp $a $b = sqrt($a^2 + $b^2)",
    "#hyp(3, 4)",
];

const SYNTAX: &[(&str, &str)] = &[
    ("$name = expr", "set a variable; $ans is the last result"),
    ("_  _2  _3", "the last result, the one before it, and so on"),
    ("@5", "the result of statement 5, as numbered in the prompt"),
    (
        "#name $a $b = expr",
        "define a function; call it as #name(1, 2)",
    ),
    ("expr where $x = 1", "name a value for one expression"),
    ("{ $x = 1; $x + 1 }", "a block; it can span several lines"),
    ("expr to unit", "convert: 6 ft to cm, 255 to hex, 2 to bin"),
    ("$  #", "list variables, list functions"),
    ("// text", "a comment"),
];

const COMMANDS: &[(&str, &str)] = &[
    (":config", "show every setting, with its default and source"),
    (":get limits", "show settings and what they do"),
    (
        ":set precision 20",
        "change a setting until rustcalc3 exits",
    ),
    (":config reset", "put every setting back to its default"),
    (":vars", "list variables, like $"),
    (":funcs", "list functions, like #"),
    (":unset $x #f", "remove variables and functions"),
    (":reset", "remove all variables and functions"),
    (":load FILE", "run the statements of a file"),
    (":time 2000!", "run a statement and show how long it took"),
    (":copy", "copy the output of the last statement"),
    (":examples", "more examples, by topic; :examples units"),
    (":clear", "clear the screen; also Ctrl-L"),
    (":help", "show this text"),
    (":version", "the version and build details"),
    (":about", "what rustcalc3 is, and where to find it"),
    (":quit", "exit; also :q or Ctrl-D"),
];

/// The topics of `:examples`: a name, a title, and examples that run in order in one session.
const TOPICS: &[(&str, &str, &[&str])] = &[
    (
        "numbers",
        "Exact numbers",
        &["1/3 + 1/6", "(1/3 + 1/7) * 21", "0.1 + 0.2 == 0.3", "2^30"],
    ),
    (
        "roots",
        "Roots, pi and e, kept exact",
        &[
            "sqrt 8",
            "sqrt 2 * sqrt 3",
            "pi/4 + pi/4",
            "cos(pi/4)",
            "atan 1",
            "ln(e^3)",
        ],
    ),
    (
        "reals",
        "Other real numbers, to any precision",
        &["sin 1", "exp(pi sqrt 163)", "pi > 3.14159", "tau == 2 pi"],
    ),
    (
        "units",
        "Units and conversions",
        &[
            "100 km/h to m/s",
            "6 ft to cm",
            "9.81 m/s^2 * 3 s",
            "5 km + 300 m",
            "1 kWh to J",
            "20 degC to degF",
        ],
    ),
    (
        "bases",
        "Bases and bits",
        &[
            "255 to hex",
            "0xff + 0b1010",
            "2^16 to bin",
            "36'zz to dec",
            "band(12, 10)",
        ],
    ),
    (
        "functions",
        "Variables, functions and blocks",
        &[
            "$r = 2",
            "pi $r^2",
            "#sq $x = $x^2",
            "#sq(12)",
            "#fact $n = if($n <= 1, 1, $n #fact($n - 1))",
            "#fact(10)",
            "$h where $h = sqrt(3^2 + 4^2)",
            "{ $a = 2; $b = 3; $a^$b }",
        ],
    ),
];

/// Rows for examples that run in order in a new session with the default settings, so the
/// values do not depend on the user's session.
fn run_examples(inputs: &[&str]) -> Vec<HelpRow> {
    let mut session = Session::new(Config::default());
    inputs
        .iter()
        .map(|input| {
            let text = match session.execute(input) {
                Ok(Outcome::Value { value, .. }) => value,
                Ok(_) => String::new(),
                Err(d) => format!("error: {}", d.message),
            };
            HelpRow {
                kind: RowKind::Example,
                input: (*input).to_owned(),
                text,
            }
        })
        .collect()
}

/// `:examples`, or `:examples TOPIC` for one topic. A topic can be shortened to a prefix that
/// names only it. An unknown topic is an error message.
pub(crate) fn examples(topic: Option<&str>) -> Result<Help, String> {
    let names = || {
        TOPICS
            .iter()
            .map(|(name, ..)| *name)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let chosen: Vec<_> = match topic {
        None => TOPICS.iter().collect(),
        Some(topic) => {
            let topic = topic.to_ascii_lowercase();
            let exact: Vec<_> = TOPICS.iter().filter(|(n, ..)| *n == topic).collect();
            let found = if exact.is_empty() {
                TOPICS
                    .iter()
                    .filter(|(n, ..)| n.starts_with(&topic))
                    .collect()
            } else {
                exact
            };
            if found.len() != 1 {
                return Err(format!(
                    "unknown topic `{topic}`; the topics are {}",
                    names()
                ));
            }
            found
        }
    };
    let sections = chosen
        .into_iter()
        .map(|(_, title, inputs)| HelpSection {
            title: (*title).to_owned(),
            rows: run_examples(inputs),
        })
        .collect();
    let (intro, outro) = if topic.is_some() {
        (String::new(), String::new())
    } else {
        (
            "Each topic runs in a new session with the default settings.".to_owned(),
            format!("Topics: {}. :examples TOPIC shows one.", names()),
        )
    };
    Ok(Help {
        intro,
        sections,
        outro,
    })
}

/// The help text. The examples run in a new session with the default settings, so the values
/// do not depend on the user's session.
pub(crate) fn help() -> Help {
    let examples = run_examples(EXAMPLES);
    let rows = |kind, list: &[(&str, &str)]| {
        list.iter()
            .map(|(input, text)| HelpRow {
                kind,
                input: (*input).to_owned(),
                text: (*text).to_owned(),
            })
            .collect()
    };
    Help {
        intro: "rustcalc3 is an exact calculator: type an expression and press Enter.".to_owned(),
        sections: vec![
            HelpSection {
                title: "Examples".to_owned(),
                rows: examples,
            },
            HelpSection {
                title: "Syntax".to_owned(),
                rows: rows(RowKind::Syntax, SYNTAX),
            },
            HelpSection {
                title: "Commands".to_owned(),
                rows: rows(RowKind::Command, COMMANDS),
            },
        ],
        outro: format!(
            "Settings, by short name (:config lists them): {}.\n:set lasts until \
             rustcalc3 exits: to keep a setting, put the :set line in the RC file.",
            rustcalc3_core::SETTINGS
                .iter()
                .chain(crate::front::SETTINGS)
                .map(rustcalc3_core::SettingInfo::short)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

impl Help {
    /// The plain text: each section's rows in two columns. An example's value follows `=>`. An
    /// empty intro or outro is left out.
    #[must_use]
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.intro.is_empty() {
            out.push(self.intro.clone());
        }
        for section in &self.sections {
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push(format!("{}:", section.title));
            let width = section.column_width();
            for row in &section.rows {
                out.push(format!("  {}{}", row.input, row.gap(width)));
            }
        }
        if !self.outro.is_empty() {
            out.push(String::new());
            out.push(self.outro.clone());
        }
        out
    }
}

impl HelpSection {
    /// The width of the first column: the widest input plus two spaces.
    #[must_use]
    pub(crate) fn column_width(&self) -> usize {
        use unicode_width::UnicodeWidthStr as _;
        self.rows.iter().map(|r| r.input.width()).max().unwrap_or(0) + 2
    }
}

impl HelpRow {
    /// The spaces after the input, so that the second column starts at `width`.
    #[must_use]
    pub(crate) fn padding(&self, width: usize) -> usize {
        use unicode_width::UnicodeWidthStr as _;
        width.saturating_sub(self.input.width())
    }

    /// The text after the input, padded so that it starts at `width`: `   => 14` for an
    /// example, `   a comment` otherwise; empty for a definition.
    #[must_use]
    pub(crate) fn gap(&self, width: usize) -> String {
        if self.text.is_empty() {
            return String::new();
        }
        let pad = " ".repeat(self.padding(width));
        match self.kind {
            RowKind::Example => format!("{pad}=> {}", self.text),
            RowKind::Syntax | RowKind::Command => format!("{pad}{}", self.text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_by_topic() {
        let all = examples(None).unwrap();
        assert_eq!(all.sections.len(), TOPICS.len());
        for row in all.sections.iter().flat_map(|s| &s.rows) {
            assert!(
                !row.text.starts_with("error"),
                "{}: {}",
                row.input,
                row.text
            );
            assert!(row.input.is_ascii(), "{}", row.input);
        }
        let units = examples(Some("UNITS")).unwrap().lines();
        assert_eq!(units[0], "Units and conversions:");
        assert!(
            units.contains(&"  20 degC to degF   => 68 °F".to_owned()),
            "{units:?}"
        );
        // A prefix that names one topic is enough; one that names several is not.
        assert_eq!(examples(Some("fun")).unwrap().sections.len(), 1);
        assert_eq!(
            examples(Some("r")).unwrap_err(),
            "unknown topic `r`; the topics are numbers, roots, reals, units, bases, functions"
        );
    }

    #[test]
    fn examples_run_without_errors() {
        let help = help();
        let examples = &help.sections[0].rows;
        assert_eq!(examples.len(), EXAMPLES.len());
        for row in examples {
            assert!(
                !row.text.starts_with("error"),
                "{}: {}",
                row.input,
                row.text
            );
        }
        let lines = help.lines();
        assert!(lines.contains(&"  2 + 3 * 4                       => 14".to_owned()));
        assert!(
            lines.contains(&"  sqrt 8                          => 2√2 ≈ 2.828427125".to_owned())
        );
        assert!(lines.contains(&"  #hyp $a $b = sqrt($a^2 + $b^2)".to_owned()));
        assert!(lines.contains(&"  :load FILE         run the statements of a file".to_owned()));
        // The examples are written as they are typed: in ASCII.
        for row in help.sections.iter().flat_map(|s| &s.rows) {
            assert!(row.input.is_ascii(), "{}", row.input);
        }
    }
}
