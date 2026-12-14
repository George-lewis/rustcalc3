//! Lexer, parser and canonical rendering (spec chapter 2).

pub(crate) mod ast;
pub(crate) mod command;
pub(crate) mod highlight;
pub(crate) mod lexer;
pub(crate) mod parser;
pub(crate) mod render;
pub(crate) mod suggest;
#[cfg(test)]
mod tests;
pub(crate) mod token;
