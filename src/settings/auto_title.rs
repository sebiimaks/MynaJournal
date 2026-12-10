use backend::datetime::Local;
use serde::{Deserialize, Serialize};

use super::DateFormat;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum AutoTitle {
    Literal(String),
    Computed { kind: ComputedKind },
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ComputedKind {
    Date,
}

impl AutoTitle {
    pub fn resolve(&self, date_format: DateFormat) -> String {
        match self {
            Self::Literal(text) => text.clone(),
            Self::Computed { kind } => match kind {
                ComputedKind::Date => date_format.format_input(Local::now().date_naive()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_literal_returns_text() {
        let value = AutoTitle::Literal(String::from("Hello world"));
        assert_eq!(value.resolve(DateFormat::Default), "Hello world");
    }

    #[test]
    fn custom_title_keeps_date_directives_literal() {
        let value = AutoTitle::Literal(String::from("Journal %Y-%m-%d %% 🌿"));
        for name in DateFormat::CHOICES {
            let format = serde_json::from_value(name.into()).unwrap();
            assert_eq!(value.resolve(format), "Journal %Y-%m-%d %% 🌿");
        }
    }

    #[test]
    fn resolve_date_matches_today() {
        let value = AutoTitle::Computed {
            kind: ComputedKind::Date,
        };
        for name in DateFormat::CHOICES {
            let format: DateFormat = serde_json::from_value(name.into()).unwrap();
            let before = format.format_input(Local::now().date_naive());
            let title = value.resolve(format);
            let after = format.format_input(Local::now().date_naive());
            assert!(title == before || title == after);
        }
    }
}
