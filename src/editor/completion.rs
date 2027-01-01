use crate::highlight::Language;
use super::snippet::snippet_template;

pub fn word_start_col(line: &str, cursor_col: usize) -> usize {
    let chars: Vec<char> = line.chars().collect();
    let mut start = cursor_col;
    while start > 0 {
        let c = chars[start - 1];
        if c.is_alphanumeric() || c == '_' { start -= 1; } else { break; }
    }
    start
}

#[derive(Clone, Debug)]
pub struct CompletionItem {
    pub text: String,
    pub detail: String,
}

pub struct Completer {
    pub active: bool,
    pub items: Vec<CompletionItem>,
    pub idx: usize,
    pub scroll_y: usize,
}

impl Completer {
    pub fn new() -> Self {
        Self { active: false, items: Vec::new(), idx: 0, scroll_y: 0 }
    }

    pub fn trigger(
        &mut self,
        line: &str,
        cursor_col: usize,
        lang: Language,
        all_lines: &[String],
        cursor_row: usize,
    ) {
        let start = word_start_col(line, cursor_col);
        let word: String = line.chars().skip(start).take(cursor_col - start).collect();
        if word.is_empty() {
            self.active = false;
            self.items.clear();
            return;
        }
        let before: String = line.chars().take(start).collect();

        let mut pool: Vec<CompletionItem> = Vec::new();

        for &kw in static_pool(lang) {
            pool.push(CompletionItem { text: kw.to_string(), detail: String::new() });
        }

        pool.extend(doc_symbols(lang, all_lines));

        if before.ends_with("self.") || before.ends_with("this.") {
            pool.extend(self_attrs(all_lines, cursor_row));
        } else if before.ends_with("crate::") || before.ends_with("std::") {
            for s in [
                "std::io", "std::fs", "std::path", "std::env",
                "std::collections", "std::sync", "std::thread",
                "std::time", "std::process", "std::fmt",
                "core::fmt", "core::mem", "core::cmp",
            ] {
                pool.push(CompletionItem { text: s.to_string(), detail: String::new() });
            }
        } else if before.ends_with("use ") {
            for s in ["std::", "core::", "crate::", "super::", "alloc::"] {
                pool.push(CompletionItem { text: s.to_string(), detail: String::new() });
            }
        } else if before.ends_with("import ") && lang == Language::Python {
            for s in [
                "os", "sys", "math", "json", "re", "time",
                "pathlib", "typing", "collections", "functools",
                "itertools", "subprocess", "threading", "asyncio",
            ] {
                pool.push(CompletionItem { text: s.to_string(), detail: "module".to_string() });
            }
        } else if lang == Language::Python && before.ends_with(".") {
            for s in [
                "append", "extend", "pop", "remove", "insert", "clear",
                "keys", "values", "items", "get", "update", "setdefault",
                "split", "join", "strip", "replace", "lower", "upper",
                "startswith", "endswith", "find", "count", "format",
                "read", "write", "close", "seek",
                "group", "groups", "match", "search", "sub",
            ] {
                pool.push(CompletionItem { text: s.to_string(), detail: "method".to_string() });
            }
        } else if lang == Language::Java && before.ends_with(".") {
            for s in [
                "length", "charAt", "substring", "equals", "contains",
                "toString", "split", "trim", "indexOf", "replace",
                "size", "add", "get", "put", "remove", "isEmpty", "iterator",
                "println", "print", "format",
            ] {
                pool.push(CompletionItem { text: s.to_string(), detail: "method".to_string() });
            }
        }

        let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut deduped: Vec<CompletionItem> = Vec::new();
        for item in pool {
            if item.text.is_empty() || item.text == word { continue; }
            if !item.text.starts_with(&word) { continue; }
            if let Some(&idx) = seen.get(&item.text) {
                if deduped[idx].detail.is_empty() && !item.detail.is_empty() {
                    deduped[idx].detail = item.detail;
                }
            } else {
                seen.insert(item.text.clone(), deduped.len());
                deduped.push(item);
            }
        }

        if snippet_template(lang, &word).is_some() {
            deduped.retain(|it| it.text != word);
            deduped.insert(0, CompletionItem { text: word.clone(), detail: "snippet".to_string() });
            self.items = deduped;
            self.idx = 0;
            self.scroll_y = 0;
            self.active = true;
            return;
        }

        deduped.sort_by(|a, b| {
            a.text.len().cmp(&b.text.len()).then_with(|| a.text.cmp(&b.text))
        });
        self.items = deduped;
        self.idx = 0;
        self.scroll_y = 0;
        self.active = !self.items.is_empty();
    }

    pub fn next(&mut self, max_h: usize) {
        if !self.items.is_empty() {
            self.idx = (self.idx + 1) % self.items.len();
            self.clamp_scroll(max_h);
        }
    }

    pub fn prev(&mut self, max_h: usize) {
        if !self.items.is_empty() {
            self.idx = if self.idx == 0 { self.items.len() - 1 } else { self.idx - 1 };
            self.clamp_scroll(max_h);
        }
    }

    pub fn clamp_scroll(&mut self, max_h: usize) {
        if self.idx < self.scroll_y {
            self.scroll_y = self.idx;
        } else if self.idx >= self.scroll_y + max_h {
            self.scroll_y = self.idx + 1 - max_h;
        }
    }

    pub fn current(&self) -> Option<&str> {
        self.items.get(self.idx).map(|it| it.text.as_str())
    }

    pub fn close(&mut self) {
        self.active = false;
        self.items.clear();
    }
}

fn static_pool(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Rust => &[
            "let", "fn", "mut", "match", "pub", "use", "impl", "struct", "enum", "trait",
            "println!", "format!", "vec!", "String", "Option", "Result", "Some", "None", "Ok", "Err",
            "self", "return", "if", "else", "for", "while", "loop", "mod", "move", "async",
            "await", "where", "type", "static", "const", "unsafe", "extern", "ref", "dyn",
            "Box", "Vec", "HashMap", "HashSet", "BTreeMap", "Arc", "Rc", "Cell", "RefCell",
            "Mutex", "RwLock", "Duration", "Instant", "Path", "PathBuf", "Iterator",
            "bool", "char", "str",
            "i8", "i16", "i32", "i64", "i128", "isize",
            "u8", "u16", "u32", "u64", "u128", "usize",
            "f32", "f64",
        ],
        Language::Python => &[
            "def", "class", "import", "from", "return", "if", "elif", "else", "for", "while",
            "try", "except", "finally", "with", "as", "lambda", "pass", "break", "continue",
            "global", "nonlocal", "assert", "yield", "raise", "del", "in", "is", "not", "and", "or",
            "None", "True", "False", "self", "cls", "print", "len", "range", "str", "int",
            "float", "list", "dict", "set", "tuple", "type", "isinstance", "super", "open",
            "enumerate", "zip", "map", "filter", "sum", "min", "max", "abs", "round",
            "sorted", "reversed", "any", "all", "hasattr", "getattr", "setattr",
            "bool", "bytes", "complex", "bytearray", "memoryview", "frozenset", "object",
            "async", "await", "match", "case",
        ],
        Language::Java => &[
            "public", "private", "protected", "static", "final", "void", "class", "interface",
            "extends", "implements", "import", "package", "new", "return", "if", "else",
            "for", "while", "switch", "case", "break", "continue", "try", "catch", "finally",
            "throw", "throws", "System.out.println", "System.out.print", "String", "Integer",
            "Double", "Boolean", "List", "ArrayList", "Map", "HashMap", "Set", "HashSet",
            "Override", "Autowired", "SpringBootApplication", "GetMapping", "PostMapping",
            "true", "false", "null", "this", "super",
            "abstract", "assert", "boolean", "byte", "char", "double", "float", "int", "long", "short",
            "default", "do", "enum", "instanceof", "native", "synchronized", "transient", "volatile",
            "const", "goto", "strictfp",
            "var", "record", "sealed", "yield",
        ],
        Language::Toml => &[
            "name", "version", "edition", "authors", "description", "license",
            "readme", "keywords", "categories", "repository", "homepage", "documentation",
            "dependencies", "dev-dependencies", "build-dependencies", "features", "workspace",
            "members", "exclude", "default", "profile", "release", "debug", "opt-level",
            "lto", "codegen-units", "panic", "strip", "package", "lib", "bin", "example",
            "test", "bench", "path", "crate-type", "proc-macro", "harness",
        ],
        Language::Yaml => &[
            "name", "on", "jobs", "steps", "uses", "with", "run", "env", "if", "needs",
            "runs-on", "ubuntu-latest", "windows-latest", "macos-latest", "true", "false", "null",
            "strategy", "matrix", "permissions", "concurrency", "timeout-minutes",
            "container", "services", "volumes", "outputs", "artifacts", "cache",
        ],
        Language::Plain => &[],
    }
}

fn push_item(out: &mut Vec<CompletionItem>, text: &str, detail: &str) {
    let text = text.trim();
    if text.is_empty() { return; }
    if !text.chars().next().map_or(false, |c| c.is_alphabetic() || c == '_') { return; }
    if !text.chars().all(|c| c.is_alphanumeric() || c == '_') { return; }
    let detail = detail.trim();
    if let Some(existing) = out.iter_mut().find(|it| it.text == text) {
        if existing.detail.is_empty() && !detail.is_empty() {
            existing.detail = detail.to_string();
        }
    } else {
        out.push(CompletionItem { text: text.to_string(), detail: detail.to_string() });
    }
}

fn doc_symbols(lang: Language, lines: &[String]) -> Vec<CompletionItem> {
    let mut out: Vec<CompletionItem> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('*') {
            continue;
        }
        match lang {
            Language::Rust => extract_rust(trimmed, &mut out),
            Language::Python => extract_python(trimmed, &mut out),
            Language::Java => extract_java(trimmed, &mut out),
            Language::Toml | Language::Yaml | Language::Plain => {
                if let Some(pos) = trimmed.find('=') {
                    let key = trimmed[..pos].trim();
                    if !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                        push_item(&mut out, key, "");
                    }
                }
                if let Some(pos) = trimmed.find(':') {
                    let key = trimmed[..pos].trim();
                    if !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                        push_item(&mut out, key, "");
                    }
                }
            }
        }
    }
    out
}

fn extract_rust(trimmed: &str, out: &mut Vec<CompletionItem>) {
    let mut s = trimmed;
    loop {
        let mut stripped = false;
        for prefix in ["pub(crate) ", "pub(super) ", "pub ", "async ", "unsafe ", "move ", "extern "] {
            if let Some(rest) = s.strip_prefix(prefix) { s = rest; stripped = true; break; }
        }
        if !stripped { break; }
    }
    for kw in ["fn ", "struct ", "enum ", "trait ", "type ", "mod "] {
        if let Some(rest) = s.strip_prefix(kw) {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            push_item(out, &name, kw.trim());
        }
    }
    for kw in ["const ", "static "] {
        if let Some(rest) = trimmed.strip_prefix(kw) {
            let rest = rest.trim_start_matches("mut ");
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let detail = if let Some(colon) = rest.find(':') {
                rest[colon + 1..].split('=').next().unwrap_or("").trim().to_string()
            } else { kw.trim().to_string() };
            push_item(out, &name, &detail);
        }
    }
    if let Some(rest) = trimmed.strip_prefix("let ") {
        let rest = rest.trim_start_matches("mut ");
        if rest.starts_with('(') {
            if let Some(close) = rest.find(')') {
                let inner = &rest[1..close];
                for part in inner.split(',') {
                    let n: String = part.trim().trim_start_matches("mut ")
                        .chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                    push_item(out, &n, "local");
                }
            }
        } else {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let after_name = rest[name.len()..].trim_start();
            let detail = if let Some(after_colon) = after_name.strip_prefix(':') {
                after_colon.split('=').next().unwrap_or("").trim().to_string()
            } else {
                String::new()
            };
            push_item(out, &name, &detail);
        }
    }
    if s.starts_with("fn ") {
        if let Some(paren) = s.find('(') {
            if let Some(close) = s[paren..].find(')') {
                let inner = &s[paren + 1..paren + close];
                for part in inner.split(',') {
                    let part = part.trim().trim_start_matches("mut ");
                    if let Some(colon) = part.find(':') {
                        let name = part[..colon].trim();
                        let ty = part[colon + 1..].trim();
                        push_item(out, name, ty);
                    }
                }
            }
        }
    }
    if let Some(rest) = trimmed.strip_prefix("for ") {
        let rest = rest.trim_start_matches("mut ");
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !name.is_empty() && rest.contains(" in ") {
            push_item(out, &name, "local");
        }
    }
    if !trimmed.starts_with("let ") && !trimmed.starts_with("fn ") && !trimmed.contains("fn ") {
        if let Some(colon) = trimmed.find(':') {
            let before = trimmed[..colon].trim()
                .trim_start_matches("pub ")
                .trim_start_matches("pub(crate) ")
                .trim();
            if !before.is_empty()
                && before.chars().all(|c| c.is_alphanumeric() || c == '_')
                && !before.starts_with(|c: char| c.is_uppercase())
            {
                let ty = trimmed[colon + 1..].trim_end_matches(',').trim();
                push_item(out, before, ty);
            }
        }
    }
}

fn extract_python(trimmed: &str, out: &mut Vec<CompletionItem>) {
    let code = trimmed.split('#').next().unwrap_or(trimmed).trim();
    for kw in ["def ", "class "] {
        if let Some(rest) = code.strip_prefix(kw) {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            push_item(out, &name, kw.trim());
            if kw == "def " {
                if let Some(paren) = code.find('(') {
                    if let Some(close) = code[paren..].find(')') {
                        let inner = &code[paren + 1..paren + close];
                        for p in inner.split(',') {
                            let p = p.trim().trim_start_matches('*').trim();
                            let (name_part, ty_part) = if let Some(colon) = p.find(':') {
                                (&p[..colon], p[colon + 1..].split('=').next().unwrap_or("").trim())
                            } else {
                                (p.split('=').next().unwrap_or(""), "")
                            };
                            let n: String = name_part.trim()
                                .chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                            if n != "self" && n != "cls" {
                                push_item(out, &n, ty_part);
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(rest) = code.strip_prefix("for ") {
        if let Some(pos) = rest.find(" in ") {
            for part in rest[..pos].split(',') {
                let n = part.trim().trim_start_matches('(').trim_end_matches(')').trim();
                push_item(out, n, "local");
            }
        }
    }
    if code.starts_with("with ") {
        if let Some(pos) = code.rfind(" as ") {
            let after = &code[pos + 4..];
            let n: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            push_item(out, &n, "local");
        }
    }
    if code.starts_with("except ") {
        if let Some(pos) = code.rfind(" as ") {
            let after = &code[pos + 4..];
            let n: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            push_item(out, &n, "except");
        }
    }
    if let Some(eq) = find_assignment_eq(code) {
        let lhs = code[..eq].trim()
            .trim_start_matches('(').trim_end_matches(')').trim();
        for part in lhs.split(',') {
            let part = part.trim();
            let (name, ty) = if let Some(colon) = part.find(':') {
                (part[..colon].trim(), part[colon + 1..].trim())
            } else {
                (part, "")
            };
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                push_item(out, name, ty);
            }
        }
    }
    if let Some(rest) = code.strip_prefix("import ") {
        for part in rest.split(',') {
            let name = part.split_whitespace().next().unwrap_or("");
            push_item(out, name, "import");
        }
    }
    if let Some(rest) = code.strip_prefix("from ") {
        if let Some(module) = rest.split_whitespace().next() {
            push_item(out, module, "import");
        }
    }
}

fn extract_java(trimmed: &str, out: &mut Vec<CompletionItem>) {
    let code = trimmed.split("//").next().unwrap_or(trimmed).trim();
    if code.is_empty() { return; }

    for kw in ["class ", "interface ", "enum ", "record "] {
        if let Some(pos) = code.find(kw) {
            let rest = &code[pos + kw.len()..];
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            push_item(out, &name, kw.trim());
        }
    }

    if let Some(paren) = code.find('(') {
        if let Some(close) = code[paren..].find(')') {
            let inner = &code[paren + 1..paren + close];
            let before_paren = code[..paren].trim();
            let before_last = before_paren.split_whitespace().last().unwrap_or("");

            if before_last == "for" {
                if let Some(colon) = inner.find(':') {
                    parse_java_decl(inner[..colon].trim(), out);
                } else {
                    if let Some(first_stmt) = inner.split(';').next() {
                        let lhs = if let Some(eq) = first_stmt.find('=') {
                            first_stmt[..eq].trim()
                        } else {
                            first_stmt.trim()
                        };
                        parse_java_decl(lhs, out);
                    }
                }
            } else if before_last == "catch" {
                parse_java_decl(inner.trim(), out);
            } else if !before_paren.contains('=')
                && !matches!(before_last, "if" | "while" | "switch" | "synchronized" | "return")
                && !before_paren.ends_with("new")
            {
                if before_paren.split_whitespace().count() >= 2 {
                    if !before_last.is_empty()
                        && before_last.chars().all(|c| c.is_alphanumeric() || c == '_')
                        && !before_last.chars().next().map_or(false, |c| c.is_lowercase() && before_paren.split_whitespace().count() == 1)
                    {
                        let ret = before_paren[..before_paren.rfind(before_last).unwrap_or(0)].trim();
                        if !ret.is_empty() {
                            push_item(out, before_last, ret);
                        }
                    }
                }
                for part in inner.split(',') {
                    parse_java_decl(part, out);
                }
            }
        }
    }

    for stmt in code.split(';') {
        let stmt = stmt.trim();
        if stmt.is_empty() || stmt.contains('(') { continue; }
        let lhs = if let Some(eq) = stmt.find('=') {
            stmt[..eq].trim()
        } else {
            stmt
        };
        if lhs.contains('[') && lhs.contains(']') && lhs.find('=').is_some() {
            continue;
        }
        parse_java_decl(lhs, out);
    }
}

fn parse_java_decl(s: &str, out: &mut Vec<CompletionItem>) {
    let s = s.trim();
    if s.is_empty() || s.contains('=') && s.find('=').map_or(false, |i| i + 1 < s.len() && s.as_bytes()[i + 1] == b'=') {
        return;
    }
    let s = s.split('=').next().unwrap_or(s).trim();

    let mut tokens: Vec<&str> = s.split_whitespace().collect();
    while let Some(first) = tokens.first() {
        if matches!(*first, "public" | "private" | "protected" | "static" | "final"
            | "volatile" | "transient" | "abstract" | "synchronized" | "native") {
            tokens.remove(0);
        } else if first.starts_with('@') {
            tokens.remove(0);
        } else {
            break;
        }
    }
    if tokens.len() < 2 { return; }

    let mut var = *tokens.last().unwrap();
    var = var.trim_end_matches(';').trim_end_matches(')').trim_end_matches("[]");
    if var.is_empty() || !var.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return;
    }
    if !var.chars().next().map_or(false, |c| c.is_lowercase() || c == '_') {
        return;
    }
    let type_str = tokens[..tokens.len() - 1].join(" ");
    if matches!(type_str.as_str(), "return" | "new" | "throw" | "package" | "import") {
        return;
    }
    push_item(out, var, &type_str);
}

fn find_assignment_eq(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_str: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' { i += 2; continue; }
            if b == q { in_str = None; }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' { in_str = Some(b); i += 1; continue; }
        if b == b'=' {
            let prev = if i > 0 { bytes[i - 1] } else { 0 };
            let next = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
            if next == b'=' { i += 2; continue; }
            if matches!(prev, b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b':' | b'=') {
                i += 1;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

fn self_attrs(lines: &[String], cursor_row: usize) -> Vec<CompletionItem> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > cursor_row + 50 { break; }
        let trimmed = line.trim();
        for prefix in ["self.", "this."] {
            if let Some(pos) = trimmed.find(prefix) {
                let rest = &trimmed[pos + prefix.len()..];
                let name: String = rest.chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                push_item(&mut out, &name, "field");
            }
        }
    }
    out
}
