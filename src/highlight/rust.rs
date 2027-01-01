use super::HighlightSpan;
use crossterm::style::Color;

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "yield",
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

        if c == '"' {
            i += 1;
            let mut in_brace = false;
            let mut brace_start = 0;
            let mut current_text = String::from("\"");
            
            while i < n {
                let sc = chars[i];
                if sc == '{' && !in_brace {
                    if !current_text.is_empty() {
                        spans.push(HighlightSpan { text: current_text.clone(), color: Color::Green });
                        current_text.clear();
                    }
                    in_brace = true;
                    brace_start = i;
                } else if sc == '}' && in_brace {
                    let var_text: String = chars[brace_start..=i].iter().collect();
                    spans.push(HighlightSpan { text: var_text, color: Color::Red });
                    in_brace = false;
                } else if !in_brace {
                    current_text.push(sc);
                }

                if sc == '\\' && i + 1 < n {
                    if !in_brace { current_text.push(chars[i + 1]); }
                    i += 2;
                    continue;
                }
                
                if sc == '"' && !in_brace {
                    i += 1;
                    break;
                }
                i += 1;
            }
            
            if !current_text.is_empty() {
                spans.push(HighlightSpan { text: current_text, color: Color::Green });
            }
            if in_brace {
                let var_text: String = chars[brace_start..i].iter().collect();
                spans.push(HighlightSpan { text: var_text, color: Color::Red });
            }
            continue;
        }

        if i + 1 < n && c == '!' {
            spans.push(HighlightSpan { text: "!".to_string(), color: Color::Reset });
            i += 1;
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

        if c.is_ascii_digit() {
            let start = i;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text: num, color: Color::Red });
            continue;
        }

        spans.push(HighlightSpan { text: c.to_string(), color: crate::theme::SYNTAX_PUNCT });
        i += 1;
    }

    spans
}
