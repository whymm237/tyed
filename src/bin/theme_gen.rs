use std::env;
use std::fs;
use std::process;

#[path = "../theme_io.rs"]
mod theme_io;

use theme_io::{ThemeEntry, read_file, write_file};
use crossterm::style::Color;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        process::exit(1);
    }
    match args[0].as_str() {
        "compile" | "c" => {
            if args.len() < 3 {
                eprintln!("usage: theme_gen compile <in.txt> <out.bin>");
                process::exit(1);
            }
            do_compile(&args[1], &args[2]);
        }
        "dump" | "d" => {
            if args.len() < 2 {
                eprintln!("usage: theme_gen dump <file.bin>");
                process::exit(1);
            }
            do_dump(&args[1]);
        }
        "list" | "l" => do_list(),
        "help" | "-h" | "--help" => print_help(),
        _ => {
            eprintln!("unknown command: {}", args[0]);
            print_help();
            process::exit(1);
        }
    }
}

fn print_help() {
    println!("tyed-theme-gen — compile tyed theme text files to binary");
    println!();
    println!("Commands:");
    println!("  compile <in.txt> <out.bin>   compile text theme → binary");
    println!("  dump    <file.bin>           decode & print binary theme");
    println!("  list                         list keys from data/theme/default.txt");
    println!();
    println!("Text format: [section] headers (like default.txt) OR flat key=value.");
    println!("Colors: #RRGGBB, #RGB, or named (black/red/green/.../reset).");
    println!();
    println!("After compile, point tyed at it with:");
    println!("  TYED_THEME=<out.bin> cargo run");
    println!("  (or copy to data/theme/custom.bin for default load)");
}

fn do_compile(in_path: &str, out_path: &str) {
    let src = match fs::read_to_string(in_path) {
        Ok(s) => s,
        Err(e) => { eprintln!("cannot read {}: {}", in_path, e); process::exit(1); }
    };
    let entries = parse_theme_text(&src);
    if entries.is_empty() {
        eprintln!("no entries in {}", in_path);
        process::exit(1);
    }
    if let Err(e) = write_file(out_path, &entries) {
        eprintln!("cannot write {}: {}", out_path, e);
        process::exit(1);
    }
    println!("wrote {} entries → {} ({} bytes)", entries.len(), out_path,
        fs::metadata(out_path).map(|m| m.len()).unwrap_or(0));
}

fn do_dump(path: &str) {
    use std::io::{self, Write};
    let entries = match read_file(path) {
        Ok(e) => e,
        Err(e) => { eprintln!("cannot read {}: {}", path, e); process::exit(1); }
    };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if writeln!(out, "# {} entries from {}", entries.len(), path).is_err() { return; }
    for e in &entries {
        let tag = if e.is_bg { "bg" } else { "fg" };
        if writeln!(out, "{:<28} {:<10} {}", e.key, color_str(e.color), tag).is_err() {
            return; // broken pipe (e.g. `| head`) — exit cleanly
        }
    }
}

fn do_list() {
    use std::io::{self, Write};
    let src = fs::read_to_string("data/theme/default.txt").unwrap_or_default();
    let entries = parse_theme_text(&src);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for e in &entries {
        if writeln!(out, "{}", e.key).is_err() {
            return;
        }
    }
}

fn parse_theme_text(src: &str) -> Vec<ThemeEntry> {
    let first = src.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("");
    let use_sections = first.starts_with('[');
    let mut section = String::new();
    let mut entries = Vec::new();
    for (lineno, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if use_sections && line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len()-1].trim().to_uppercase().replace('.', "_");
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            eprintln!("line {}: missing '='", lineno + 1);
            continue;
        };
        let key_up = k.trim().to_uppercase();
        let full = if section.is_empty() { key_up } else { format!("{}_{}", section, key_up) };
        let is_bg = full.ends_with("_BG");
        let color = match parse_color(v.trim()) {
            Some(c) => c,
            None => {
                eprintln!("line {}: bad color '{}'", lineno + 1, v.trim());
                continue;
            }
        };
        entries.push(ThemeEntry { key: full, color, is_bg });
    }
    entries
}

fn parse_color(s: &str) -> Option<Color> {
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(Color::Rgb {
                r: u8::from_str_radix(&hex[0..2], 16).ok()?,
                g: u8::from_str_radix(&hex[2..4], 16).ok()?,
                b: u8::from_str_radix(&hex[4..6], 16).ok()?,
            });
        }
        if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(Color::Rgb { r, g, b });
        }
        return None;
    }
    match s.to_lowercase().as_str() {
        "black" => Some(Color::Black),
        "darkgray" | "darkgrey" => Some(Color::DarkGrey),
        "red" => Some(Color::Red),
        "darkred" => Some(Color::DarkRed),
        "green" => Some(Color::Green),
        "darkgreen" => Some(Color::DarkGreen),
        "yellow" => Some(Color::Yellow),
        "darkyellow" => Some(Color::DarkYellow),
        "blue" => Some(Color::Blue),
        "darkblue" => Some(Color::DarkBlue),
        "magenta" => Some(Color::Magenta),
        "darkmagenta" => Some(Color::DarkMagenta),
        "cyan" => Some(Color::Cyan),
        "darkcyan" => Some(Color::DarkCyan),
        "white" => Some(Color::White),
        "gray" | "grey" => Some(Color::Grey),
        "reset" => Some(Color::Reset),
        _ => None,
    }
}

fn color_str(c: Color) -> String {
    use Color::*;
    match c {
        Rgb { r, g, b } => format!("#{:02x}{:02x}{:02x}", r, g, b),
        Black => "black".into(), DarkGrey => "darkgrey".into(),
        Red => "red".into(), DarkRed => "darkred".into(),
        Green => "green".into(), DarkGreen => "darkgreen".into(),
        Yellow => "yellow".into(), DarkYellow => "darkyellow".into(),
        Blue => "blue".into(), DarkBlue => "darkblue".into(),
        Magenta => "magenta".into(), DarkMagenta => "darkmagenta".into(),
        Cyan => "cyan".into(), DarkCyan => "darkcyan".into(),
        White => "white".into(), Grey => "grey".into(),
        Reset => "reset".into(),
        other => format!("{:?}", other),
    }
}
