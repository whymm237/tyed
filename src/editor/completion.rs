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

pub struct Completer {
    pub active: bool,
    pub words: Vec<String>,
    pub idx: usize,
    pub scroll_y: usize,
}

impl Completer {
    pub fn new() -> Self {
        Self { active: false, words: Vec::new(), idx: 0, scroll_y: 0 }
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
            self.words.clear();
            return;
        }
        let before: String = line.chars().take(start).collect();

        let mut pool: Vec<String> = Vec::new();
        pool.extend(static_pool(lang).iter().map(|s| s.to_string()));
        pool.extend(doc_symbols(lang, all_lines));

        if before.ends_with("self.") || before.ends_with("this.") {
            pool.extend(self_attrs(all_lines, cursor_row));
        } else if before.ends_with("crate::") || before.ends_with("std::") {
            pool.extend([
                "std::io", "std::fs", "std::path", "std::env",
                "std::collections", "std::sync", "std::thread",
                "std::time", "std::process", "std::fmt",
                "core::fmt", "core::mem", "core::cmp",
            ].iter().map(|s| s.to_string()));
        } else if before.ends_with("use ") {
            pool.extend([
                "std::", "core::", "crate::", "super::", "alloc::",
            ].iter().map(|s| s.to_string()));
        } else if before.ends_with("import ") && lang == Language::Python {
            pool.extend([
                "os", "sys", "math", "json", "re", "time",
                "pathlib", "typing", "collections", "functools",
                "itertools", "subprocess", "threading", "asyncio",
            ].iter().map(|s| s.to_string()));
        } else if lang == Language::Python && before.ends_with(".") {
            pool.extend([
                "append", "extend", "pop", "remove", "insert", "clear",
                "keys", "values", "items", "get", "update", "setdefault",
                "split", "join", "strip", "replace", "lower", "upper",
                "startswith", "endswith", "find", "count", "format",
                "read", "write", "close", "seek",
                "group", "groups", "match", "search", "sub",
            ].iter().map(|s| s.to_string()));
        } else if lang == Language::Java && before.ends_with(".") {
            pool.extend([
                "length", "charAt", "substring", "equals", "contains",
                "toString", "split", "trim", "indexOf", "replace",
                "size", "add", "get", "put", "remove", "isEmpty", "iterator",
                "println", "print", "format",
            ].iter().map(|s| s.to_string()));
        }

        let mut seen = std::collections::HashSet::new();
        self.words = pool.into_iter()
            .filter(|w| !w.is_empty() && w != &word)
            .filter(|w| w.starts_with(&word))
            .filter(|w| seen.insert(w.clone()))
            .collect();

        // 实时模板触发词完整输入时置顶
        if snippet_template(lang, &word).is_some() {
            if let Some(pos) = self.words.iter().position(|w| w == &word) {
                self.words.remove(pos);
            }
            self.words.insert(0, word.clone());
            self.idx = 0;
            self.scroll_y = 0;
            self.active = true;
            return;
        }

        self.words.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        self.idx = 0;
        self.scroll_y = 0;
        self.active = !self.words.is_empty();
    }

    pub fn next(&mut self, max_h: usize) {
        if !self.words.is_empty() {
            self.idx = (self.idx + 1) % self.words.len();
            self.clamp_scroll(max_h);
        }
    }

    pub fn prev(&mut self, max_h: usize) {
        if !self.words.is_empty() {
            self.idx = if self.idx == 0 { self.words.len() - 1 } else { self.idx - 1 };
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
        self.words.get(self.idx).map(|s| s.as_str())
    }

    pub fn close(&mut self) {
        self.active = false;
        self.words.clear();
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

fn doc_symbols(lang: Language, lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        match lang {
            Language::Rust => {
                let mut s = trimmed;
                loop {
                    let mut stripped = false;
                    for prefix in ["pub(crate) ", "pub(super) ", "pub ", "async ", "unsafe ", "move ", "extern "] {
                        if let Some(rest) = s.strip_prefix(prefix) {
                            s = rest;
                            stripped = true;
                            break;
                        }
                    }
                    if !stripped { break; }
                }
                for kw in ["fn ", "struct ", "enum ", "trait ", "const ", "static ", "type ", "mod "] {
                    if let Some(rest) = s.strip_prefix(kw) {
                        let name: String = rest.chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() { out.push(name); }
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("let ") {
                    let rest = rest.trim_start_matches("mut ");
                    let name: String = rest.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() { out.push(name); }
                    if rest.starts_with('(') {
                        if let Some(close) = rest.find(')') {
                            for part in rest[1..close].split(',') {
                                let n: String = part.trim()
                                    .trim_start_matches("mut ")
                                    .chars()
                                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                                    .collect();
                                if !n.is_empty() { out.push(n); }
                            }
                        }
                    }
                }
                if let Some(paren) = trimmed.find('(') {
                    if trimmed[..paren].contains("fn ") || trimmed[..paren].ends_with("fn") {
                        if let Some(close) = trimmed[paren..].find(')') {
                            let params = &trimmed[paren + 1..paren + close];
                            for param in params.split(',') {
                                if let Some(colon) = param.find(':') {
                                    let n = param[..colon].trim()
                                        .trim_start_matches("mut ")
                                        .trim();
                                    if !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') {
                                        out.push(n.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("for ") {
                    let n: String = rest.trim_start_matches("mut ")
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !n.is_empty() && rest.contains(" in ") {
                        out.push(n);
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
                            out.push(before.to_string());
                        }
                    }
                }
            }
            Language::Python => {
                for kw in ["def ", "class "] {
                    if let Some(rest) = trimmed.strip_prefix(kw) {
                        let name: String = rest.chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() { out.push(name); }
                    }
                }
                if trimmed.starts_with("def ") {
                    if let Some(paren) = trimmed.find('(') {
                        if let Some(close) = trimmed[paren..].find(')') {
                            let params = &trimmed[paren + 1..paren + close];
                            for p in params.split(',') {
                                let p = p.trim().trim_start_matches('*').trim();
                                let n: String = p.chars()
                                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                                    .collect();
                                if !n.is_empty() && n != "self" && n != "cls" {
                                    out.push(n);
                                }
                            }
                        }
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("for ") {
                    let n: String = rest.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !n.is_empty() && rest.contains(" in ") {
                        out.push(n);
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("import ") {
                    for part in rest.split(',') {
                        let name = part.split_whitespace().next().unwrap_or("");
                        if !name.is_empty() { out.push(name.to_string()); }
                    }
                }
                if let Some(rest) = trimmed.strip_prefix("from ") {
                    if let Some(module) = rest.split_whitespace().next() {
                        if !module.is_empty() { out.push(module.to_string()); }
                    }
                }
            }
            Language::Java => {
                for kw in ["class ", "interface ", "enum ", "record "] {
                    if let Some(pos) = trimmed.find(kw) {
                        let rest = &trimmed[pos + kw.len()..];
                        let name: String = rest.chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() { out.push(name); }
                    }
                }
                if let Some(paren) = trimmed.find('(') {
                    if let Some(close) = trimmed[paren..].find(')') {
                        let params = &trimmed[paren + 1..paren + close];
                        for p in params.split(',') {
                            let last = p.split_whitespace().last().unwrap_or("");
                            let n: String = last.chars()
                                .take_while(|c| c.is_alphanumeric() || *c == '_')
                                .collect();
                            if !n.is_empty() && n.chars().next().map_or(false, |c| c.is_lowercase()) {
                                out.push(n);
                            }
                        }
                    }
                }
                if trimmed.ends_with(';') && !trimmed.contains('(') {
                    let body = trimmed.trim_end_matches(';');
                    let last = body.split_whitespace().last().unwrap_or("");
                    let n: String = last.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !n.is_empty() && n.chars().next().map_or(false, |c| c.is_lowercase()) {
                        out.push(n);
                    }
                }
            }
            Language::Toml | Language::Yaml | Language::Plain => {
                if let Some(pos) = trimmed.find('=') {
                    let key = trimmed[..pos].trim();
                    if !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                        out.push(key.to_string());
                    }
                }
                if let Some(pos) = trimmed.find(':') {
                    let key = trimmed[..pos].trim();
                    if !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                        out.push(key.to_string());
                    }
                }
            }
        }
    }
    out
}

fn self_attrs(lines: &[String], cursor_row: usize) -> Vec<String> {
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
                if !name.is_empty() { out.push(name); }
            }
        }
    }
    out
}
