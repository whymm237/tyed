use crossterm::style::Color;
use std::path::Path;

pub mod java;
pub mod python;
pub mod rust;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Language {
    Rust,
    Python,
    Java,
    Toml,
    Yaml,
    Plain,
}

impl Language {
    pub fn from_path(path: Option<&Path>) -> Self {
        let Some(p) = path else { return Language::Plain; };
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "rs" => Language::Rust,
            "py" | "pyw" | "pyi" => Language::Python,
            "java" => Language::Java,
            "toml" => Language::Toml,
            "yaml" | "yml" => Language::Yaml,
            _ => Language::Plain,
        }
    }
}

#[derive(Clone)]
pub struct HighlightSpan {
    pub text: String,
    pub color: Color,
}

pub fn highlight_line(lang: Language, line: &str) -> Vec<HighlightSpan> {
    match lang {
        Language::Rust => rust::highlight_line(line),
        Language::Python => python::highlight_line(line),
        Language::Java => java::highlight_line(line),
        Language::Toml | Language::Yaml | Language::Plain => {
            if line.is_empty() {
                Vec::new()
            } else {
                vec![HighlightSpan {
                    text: line.to_string(),
                    color: crate::theme::SYNTAX_VARIABLE,
                }]
            }
        }
    }
}
