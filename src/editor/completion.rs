use crate::highlight::Language;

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

    pub fn trigger(&mut self, line: &str, cursor_col: usize, lang: Language) {
        let start = word_start_col(line, cursor_col);
        let word: String = line.chars().skip(start).take(cursor_col - start).collect();
        
        if word.is_empty() { self.active = false; return; }

        // 【核心优化】：直接在字典里带上空格！
        let pool: &[&str] = match lang {
            Language::Rust => &[
                "let ", "fn ", "mut ", "match ", "pub ", "use ", "impl ", "struct ", "enum ", "trait ",
                "println!", "format!", "vec!", "String", "Option", "Result", "Some", "None", "Ok", "Err", 
                "self", "return ", "if ", "else ", "for ", "while ", "loop ", "mod ", "move ", "async ", 
                "await ", "where ", "type ", "static ",
            ],
            Language::Python => &[
                "def ", "class ", "import ", "from ", "return ", "if ", "elif ", "else:", "for ", "while ",
                "try:", "except ", "finally:", "with ", "as ", "lambda ", "pass", "break", "continue",
                "global ", "nonlocal ", "assert ", "yield ", "raise ", "del ", "in ", "is ", "not ", "and ", "or ",
                "None", "True", "False", "self", "cls", "print", "len", "range", "str", "int",
                "float", "list", "dict", "set", "tuple", "type", "isinstance", "super", "open",
                "enumerate", "zip", "map", "filter", "sum", "min", "max", "abs", "round",
            ],
            Language::Java => &[
                "public ", "private ", "protected ", "static ", "final ", "void ", "class ", "interface ",
                "extends ", "implements ", "import ", "package ", "new ", "return ", "if ", "else ",
                "for ", "while ", "switch ", "case ", "break", "continue", "try ", "catch ", "finally",
                "throw ", "throws ", "System.out.println", "System.out.print", "String", "Integer",
                "Double", "Boolean", "List", "ArrayList", "Map", "HashMap", "Set", "HashSet",
                "Override", "Autowired", "SpringBootApplication", "GetMapping", "PostMapping",
                "true", "false", "null", "this", "super",
            ],
            Language::Plain => &[],
        };

        self.words = pool.iter()
            .filter(|w| w.starts_with(&word) && **w != word)
            .map(|s| s.to_string())
            .collect();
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
