use super::HighlightSpan;
use crossterm::style::Color;

const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

const CONSTANTS: &[&str] = &["True", "False", "None"];

const BUILTINS: &[&str] = &[
    "print", "len", "range", "str", "int", "float", "bool", "list", "dict", "set", "tuple",
    "type", "isinstance", "super", "open", "enumerate", "zip", "map", "filter", "sum", "min",
    "max", "abs", "round", "sorted", "reversed", "any", "all", "hasattr", "getattr", "setattr",
];

pub fn highlight_line(line: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let n = chars.len();

    while i < n {
        let c = chars[i];

        if c == '#' {
            let text: String = chars[i..].iter().collect();
            spans.push(HighlightSpan { text, color: crate::theme::SYNTAX_COMMENT });
            break;
        }

        if c == '@' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            spans.push(HighlightSpan { text, color: Color::Green });
            continue;
        }

        let mut is_string = false;
        let mut prefix_len = 0;
        let mut is_format = false;
        let mut is_raw = false;
        
        if "rRbBfFuU".contains(c) {
            let mut j = i;
            while j < n && j - i < 2 && "rRbBfFuU".contains(chars[j]) {
                if chars[j] == 'f' || chars[j] == 'F' { is_format = true; }
                if chars[j] == 'r' || chars[j] == 'R' { is_raw = true; }
                j += 1;
            }
            if j < n && (chars[j] == '"' || chars[j] == '\'') {
                is_string = true;
                prefix_len = j - i;
            }
        } else if c == '"' || c == '\'' {
            is_string = true;
            prefix_len = 0;
        }

        if is_string {
            let quote_char = chars[i + prefix_len];
            let prefix_text: String = chars[i..i+prefix_len].iter().collect();
            
            let is_triple = i + prefix_len + 2 < n 
                && chars[i+prefix_len+1] == quote_char 
                && chars[i+prefix_len+2] == quote_char;

            let mut j = i + prefix_len + if is_triple { 3 } else { 1 };
            let mut in_brace = false;
            let mut brace_start = 0;
            let mut current_str = if is_triple {
                format!("{}{}{}{}", prefix_text, quote_char, quote_char, quote_char)
            } else {
                format!("{}{}", prefix_text, quote_char)
            };

            while j < n {
                let sc = chars[j];

                if is_format && !is_raw && sc == '{' && !in_brace {
                    if j + 1 < n && chars[j+1] == '{' {
                        current_str.push_str("{{");
                        j += 2;
                        continue;
                    }
                    if !current_str.is_empty() {
                        spans.push(HighlightSpan { text: current_str.clone(), color: Color::Green });
                        current_str.clear();
                    }
                    in_brace = true;
                    brace_start = j;
                } else if is_format && !is_raw && sc == '}' && in_brace {
                    let var_text: String = chars[brace_start..=j].iter().collect();
                    spans.push(HighlightSpan { text: var_text, color: Color::Red });
                    in_brace = false;
                } else if !in_brace {
                    current_str.push(sc);
                }

                if sc == '\\' && !is_raw && j + 1 < n {
                    if !in_brace { current_str.push(chars[j+1]); }
                    j += 2;
                    continue;
                }

                if !in_brace && sc == quote_char {
                    if is_triple {
                        if j + 2 < n && chars[j+1] == quote_char && chars[j+2] == quote_char {
                            j += 3;
                            break;
                        }
                    } else {
                        j += 1;
                        break;
                    }
                }
                j += 1;
            }
            
            if !current_str.is_empty() {
                spans.push(HighlightSpan { text: current_str, color: Color::Green });
            }
            if in_brace {
                let var_text: String = chars[brace_start..j].iter().collect();
                spans.push(HighlightSpan { text: var_text, color: Color::Red });
            }
            i = j;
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
            } else if CONSTANTS.contains(&word.as_str()) {
                Color::Magenta
            } else if word == "self" || word == "cls" {
                Color::Red
            } else if BUILTINS.contains(&word.as_str()) {
                Color::Cyan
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
