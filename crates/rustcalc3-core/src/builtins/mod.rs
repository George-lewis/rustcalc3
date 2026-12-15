//! The builtin operator, function and constant tables (spec chapter 4).
//!
//! Stage 1 needs only the names, to classify words (spec §2.2.4). Definitions are added in
//! stages 3 and 4.

/// An operator (spec §4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Op {
    Plus,
    Minus,
    Times,
    Divide,
    Modulo,
    Power,
    Less,
    LessEq,
    Greater,
    GreaterEq,
    Equal,
    NotEqual,
    Factorial,
}

/// The word operators of spec §4.1. They are always infix.
pub(crate) const WORD_OPS: &[(&str, Op)] = &[
    ("plus", Op::Plus),
    ("add", Op::Plus),
    ("minus", Op::Minus),
    ("sub", Op::Minus),
    ("subtract", Op::Minus),
    ("times", Op::Times),
    ("mul", Op::Times),
    ("over", Op::Divide),
    ("div", Op::Divide),
    ("divide", Op::Divide),
    ("mod", Op::Modulo),
    ("pow", Op::Power),
];

/// How many arguments a builtin function takes (spec §4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arity {
    Exactly(usize),
    AtLeast(usize),
}

macro_rules! functions {
    ($( $variant:ident: [$($name:literal),+], $arity:expr; )+) => {
        /// A builtin function (spec §4.2).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Func { $($variant),+ }

        impl Func {
            pub(crate) const ALL: &'static [Func] = &[$(Func::$variant),+];

            /// The names, primary first (spec §4: the echo uses the primary name).
            pub(crate) const fn names(self) -> &'static [&'static str] {
                match self { $(Func::$variant => &[$($name),+]),+ }
            }

            #[allow(dead_code, reason = "used by the parser in stage 2")]
            pub(crate) const fn arity(self) -> Arity {
                use Arity::{AtLeast, Exactly};
                match self { $(Func::$variant => $arity),+ }
            }
        }
    };
}

functions! {
    If: ["if"], Exactly(3);
    And: ["and"], Exactly(2);
    Or: ["or"], Exactly(2);
    Not: ["not"], Exactly(1);
    Sqrt: ["sqrt", "root"], Exactly(1);
    Cbrt: ["cbrt"], Exactly(1);
    Exp: ["exp"], Exactly(1);
    Ln: ["ln"], Exactly(1);
    Log: ["log"], Exactly(1);
    Log2: ["log2"], Exactly(1);
    Hypot: ["hypot"], Exactly(2);
    Sin: ["sin"], Exactly(1);
    Cos: ["cos"], Exactly(1);
    Tan: ["tan"], Exactly(1);
    Asin: ["asin"], Exactly(1);
    Acos: ["acos"], Exactly(1);
    Atan: ["atan"], Exactly(1);
    Atan2: ["atan2"], Exactly(2);
    Sinh: ["sinh"], Exactly(1);
    Cosh: ["cosh"], Exactly(1);
    Tanh: ["tanh"], Exactly(1);
    Abs: ["abs"], Exactly(1);
    Floor: ["floor"], Exactly(1);
    Ceil: ["ceil"], Exactly(1);
    Trunc: ["trunc"], Exactly(1);
    Round: ["round"], Exactly(1);
    Sign: ["sign"], Exactly(1);
    Fact: ["fact", "factorial"], Exactly(1);
    Max: ["max"], AtLeast(1);
    Min: ["min"], AtLeast(1);
    Randf: ["randf", "randfloat"], Exactly(2);
    Randi: ["randi", "randint"], Exactly(2);
    Band: ["band"], AtLeast(2);
    Bor: ["bor"], AtLeast(2);
    Bxor: ["bxor"], AtLeast(2);
    Bnot: ["bnot"], Exactly(1);
    Shl: ["shl"], Exactly(2);
    Shr: ["shr"], Exactly(2);
    Re: ["re"], Exactly(1);
    Im: ["im"], Exactly(1);
    Conj: ["conj"], Exactly(1);
    Arg: ["arg"], Exactly(1);
    Cis: ["cis"], Exactly(1);
}

/// A builtin constant (spec §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Const {
    Pi,
    Tau,
    E,
    Phi,
    /// The imaginary unit (spec §3.10).
    I,
}

/// The constant names. Case is ignored, so `Π` is also π.
pub(crate) const CONSTANTS: &[(&str, Const)] = &[
    ("π", Const::Pi),
    ("pi", Const::Pi),
    ("τ", Const::Tau),
    ("tau", Const::Tau),
    ("e", Const::E),
    ("φ", Const::Phi),
    ("phi", Const::Phi),
    ("i", Const::I),
];

/// The keywords (spec §2.2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Keyword {
    To,
    Where,
    With,
}

pub(crate) const KEYWORDS: &[(&str, Keyword)] = &[
    ("to", Keyword::To),
    ("where", Keyword::Where),
    ("with", Keyword::With),
];

/// Words that name a `to` target (spec §2.2.4, §7.7). They have that meaning only directly after
/// `to`; the parser checks for them. Listed here so the unit tables can be checked against them.
#[allow(dead_code, reason = "used by the parser in stage 2")]
pub(crate) const TARGET_WORDS: &[&str] = &[
    "written", "best", "base", "hex", "oct", "bin", "dec", "radix",
];

/// Lowercases a word for the case-insensitive tables (spec §2.2.4).
pub(crate) fn fold_case(word: &str) -> String {
    word.to_lowercase()
}

pub(crate) fn keyword(folded: &str) -> Option<Keyword> {
    KEYWORDS.iter().find(|(n, _)| *n == folded).map(|&(_, k)| k)
}

pub(crate) fn word_op(folded: &str) -> Option<Op> {
    WORD_OPS.iter().find(|(n, _)| *n == folded).map(|&(_, o)| o)
}

pub(crate) fn function(folded: &str) -> Option<Func> {
    Func::ALL
        .iter()
        .copied()
        .find(|f| f.names().contains(&folded))
}

pub(crate) fn constant(folded: &str) -> Option<Const> {
    CONSTANTS
        .iter()
        .find(|(n, _)| *n == folded)
        .map(|&(_, c)| c)
}

/// Every case-insensitive builtin word: keywords, target words, word operators, functions and
/// constants.
#[allow(dead_code, reason = "used by the unknown-name hint in stage 2")]
pub(crate) fn all_builtin_words() -> Vec<&'static str> {
    let mut words: Vec<&'static str> = Vec::new();
    words.extend(KEYWORDS.iter().map(|(n, _)| *n));
    words.extend(TARGET_WORDS);
    words.extend(WORD_OPS.iter().map(|(n, _)| *n));
    for f in Func::ALL {
        words.extend(f.names());
    }
    words.extend(CONSTANTS.iter().map(|(n, _)| *n));
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn no_name_is_in_two_tables() {
        // spec §2.2.4 and §4: no name appears in two tables
        let words = all_builtin_words();
        let unique: HashSet<_> = words.iter().collect();
        assert_eq!(unique.len(), words.len(), "a builtin word is listed twice");
    }

    #[test]
    fn names_are_already_lowercase() {
        for w in all_builtin_words() {
            assert_eq!(fold_case(w), w);
        }
    }

    #[test]
    fn lookups_ignore_case() {
        assert_eq!(function(&fold_case("SIN")), Some(Func::Sin));
        assert_eq!(constant(&fold_case("Pi")), Some(Const::Pi));
        assert_eq!(constant(&fold_case("Π")), Some(Const::Pi));
        assert_eq!(word_op(&fold_case("MOD")), Some(Op::Modulo));
        assert_eq!(keyword(&fold_case("WHERE")), Some(Keyword::Where));
        assert_eq!(function("pie"), None);
    }
}
