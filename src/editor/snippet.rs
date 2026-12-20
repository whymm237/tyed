use crate::highlight::Language;

pub struct SnippetSession {
    pub vars: Vec<String>,
    pub current: usize,
    pub placeholder_start: (usize, usize),
    pub start_row: usize,
    pub end_row: usize,
    pub end_pos: (usize, usize),
    pub is_rename: bool,
    pub original_lines: Option<Vec<String>>,
}

pub struct SnippetTemplate {
    pub trigger: &'static str,
    pub template: &'static str,
    pub vars: &'static [&'static str],
}

static PY_FORI: SnippetTemplate = SnippetTemplate {
    trigger: "fori",
    template: "for {i} in range({n}):\n    {END}",
    vars: &["i", "n"],
};
static PY_FOREACH: SnippetTemplate = SnippetTemplate {
    trigger: "foreach",
    template: "for {item} in {items}:\n    {END}",
    vars: &["item", "items"],
};
static PY_MAIN: SnippetTemplate = SnippetTemplate {
    trigger: "main",
    template: "if __name__ == \"__main__\":\n    {END}",
    vars: &[],
};
static JAVA_FORI: SnippetTemplate = SnippetTemplate {
    trigger: "fori",
    template: "for (int {i} = 0; {i} < {n}; {i}++) {\n    {END}\n}",
    vars: &["i", "n"],
};
static JAVA_FOREACH: SnippetTemplate = SnippetTemplate {
    trigger: "foreach",
    template: "for (var {item} : {items}) {\n    {END}\n}",
    vars: &["item", "items"],
};
static JAVA_SOUT: SnippetTemplate = SnippetTemplate {
    trigger: "sout",
    template: "System.out.println({END});",
    vars: &[],
};
static JAVA_PSVM: SnippetTemplate = SnippetTemplate {
    trigger: "psvm",
    template: "public static void main(String[] args) {\n    {END}\n}",
    vars: &[],
};

pub fn snippet_template(lang: Language, trigger: &str) -> Option<&'static SnippetTemplate> {
    match (lang, trigger) {
        (Language::Python, "fori") => Some(&PY_FORI),
        (Language::Python, "foreach") => Some(&PY_FOREACH),
        (Language::Python, "main") => Some(&PY_MAIN),
        (Language::Java, "fori") => Some(&JAVA_FORI),
        (Language::Java, "foreach") => Some(&JAVA_FOREACH),
        (Language::Java, "sout") => Some(&JAVA_SOUT),
        (Language::Java, "psvm") => Some(&JAVA_PSVM),
        _ => None,
    }
}

pub struct ExpandedSnippet {
    pub lines: Vec<String>,
    pub var_positions: Vec<Vec<(usize, usize)>>,
    pub end_pos: (usize, usize),
}

pub fn expand_template(tpl: &SnippetTemplate, indent: usize) -> ExpandedSnippet {
    let ind = " ".repeat(indent);
    let mut lines: Vec<String> = Vec::new();
    let mut var_positions: Vec<Vec<(usize, usize)>> =
        tpl.vars.iter().map(|_| Vec::new()).collect();
    let mut end_pos: (usize, usize) = (0, 0);

    let mut row: usize = 0;
    // 【fix】：col 用绝对列（含基缩进），因为 end_pos/var_positions 都会被直接
    // 当成 screen 列使用（commit_completion 里 cursor_col = end_pos.1）
    let mut col: usize = indent;
    let mut cur = String::new();
    cur.push_str(&ind);

    let s = tpl.template;
    let mut i = 0;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        if ch == '\n' {
            lines.push(std::mem::take(&mut cur));
            row += 1;
            col = indent;
            cur.push_str(&ind);
            i += 1;
        } else if ch == '{' {
            if let Some(close_rel) = s[i + 1..].find('}') {
                let token = &s[i + 1..i + 1 + close_rel];
                if token == "END" {
                    end_pos = (row, col);
                    i += close_rel + 2;
                } else if let Some(var_idx) = tpl.vars.iter().position(|v| *v == token) {
                    var_positions[var_idx].push((row, col));
                    cur.push_str(token);
                    col += token.chars().count();
                    i += close_rel + 2;
                } else {
                    cur.push('{');
                    col += 1;
                    i += 1;
                }
            } else {
                cur.push('{');
                col += 1;
                i += 1;
            }
        } else {
            cur.push(ch);
            col += 1;
            i += ch.len_utf8();
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }

    ExpandedSnippet {
        lines,
        var_positions,
        end_pos,
    }
}
