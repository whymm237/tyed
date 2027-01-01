use super::HighlightSpan;
use crossterm::style::Color;

const KEYWORDS: &[&str] = &[
    "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const",
    "continue", "default", "do", "double", "else", "enum", "extends", "final", "finally",
    "float", "for", "goto", "if", "implements", "import", "instanceof", "int", "interface",
    "long", "native", "new", "package", "private", "protected", "public", "return", "short",
    "static", "strictfp", "super", "switch", "synchronized", "this", "throw", "throws",
    "transient", "try", "void", "volatile", "while", "true", "false", "null", "var", "record",
];

pub fn highlight_line(line: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let n = chars.len();

    while i < n {
        let c = chars[i];

        if i + 1 < n && c == '/' && chars[i + 1] == '/' {
            let text: String = chars[i..].iter().collect();
            spans.push(HighlightSpan { text, color: crate::theme::SYNTAX_COMMENT });
            break;
        }
        
        if i + 1 < n && c == '/' && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            while i + 1 < n {
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text, color: crate::theme::SYNTAX_COMMENT });
            continue;
        }

        if c == '@' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text, color: Color::Green });
            continue;
        }

        if c == '"' {
            let start = i;
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                } else if chars[i] == '"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            let text: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text, color: Color::Green });
            continue;
        }

        if c == '\'' {
            let start = i;
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                } else if chars[i] == '\'' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            let text: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text, color: Color::Green });
            continue;
        }

        if c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text: num, color: Color::Red });
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();

            let color = if KEYWORDS.contains(&word.as_str()) {
                Color::Magenta
            } else if word.chars().next().unwrap().is_uppercase() {
                Color::Yellow
            } else {
                let mut j = i;
                while j < n && chars[j] == ' ' { j += 1; }
                if j < n && chars[j] == '(' {
                    Color::Cyan
                } else {
                    Color::Reset
                }
            };
            spans.push(HighlightSpan { text: word, color });
            continue;
        }

        spans.push(HighlightSpan { text: c.to_string(), color: crate::theme::SYNTAX_PUNCT });
        i += 1;
    }

    spans
}
