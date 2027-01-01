use crossterm::style::Color;
use std::fs;
use std::io;

const VERSION: u8 = 1;
const KIND_RGB: u8 = 0;
const KIND_NAMED: u8 = 1;
const KIND_RESET: u8 = 2;

pub struct ThemeEntry {
    pub key: String,
    pub color: Color,
    pub is_bg: bool,
}

pub fn encode(entries: &[ThemeEntry]) -> Vec<u8> {
    let mut pool = Vec::new();
    let mut offsets = Vec::with_capacity(entries.len());
    for e in entries {
        let off = pool.len() as u32;
        pool.extend_from_slice(e.key.as_bytes());
        offsets.push((off, e.key.len() as u16));
    }
    let mut out = Vec::with_capacity(16 + pool.len() + entries.len() * 12);
    out.extend_from_slice(b"TYTH");
    out.push(VERSION);
    out.extend_from_slice(&[0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&(pool.len() as u32).to_le_bytes());
    out.extend_from_slice(&pool);
    for (i, e) in entries.iter().enumerate() {
        let (off, klen) = offsets[i];
        out.extend_from_slice(&off.to_le_bytes());
        out.extend_from_slice(&klen.to_le_bytes());
        let (kind, r, g, b, named) = color_to_bytes(e.color);
        out.push(kind);
        out.push(if e.is_bg { 1 } else { 0 });
        out.push(r);
        out.push(g);
        out.push(b);
        out.push(named);
    }
    out
}

fn color_to_bytes(c: Color) -> (u8, u8, u8, u8, u8) {
    match c {
        Color::Rgb { r, g, b } => (KIND_RGB, r, g, b, 0),
        Color::Reset => (KIND_RESET, 0, 0, 0, 0),
        other => (KIND_NAMED, 0, 0, 0, named_to_index(other)),
    }
}

fn named_to_index(c: Color) -> u8 {
    use Color::*;
    match c {
        Black => 0, DarkRed => 1, DarkGreen => 2, DarkYellow => 3,
        DarkBlue => 4, DarkMagenta => 5, DarkCyan => 6, Grey => 7,
        DarkGrey => 8, Red => 9, Green => 10, Yellow => 11,
        Blue => 12, Magenta => 13, Cyan => 14, White => 15,
        _ => 0,
    }
}

fn index_to_named(i: u8) -> Color {
    use Color::*;
    match i {
        0 => Black, 1 => DarkRed, 2 => DarkGreen, 3 => DarkYellow,
        4 => DarkBlue, 5 => DarkMagenta, 6 => DarkCyan, 7 => Grey,
        8 => DarkGrey, 9 => Red, 10 => Green, 11 => Yellow,
        12 => Blue, 13 => Magenta, 14 => Cyan, 15 => White,
        _ => Reset,
    }
}

pub fn decode(bytes: &[u8]) -> io::Result<Vec<ThemeEntry>> {
    if bytes.len() < 16 || &bytes[0..4] != b"TYTH" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad magic/header"));
    }
    let version = bytes[4];
    if version != VERSION {
        return Err(io::Error::new(io::ErrorKind::InvalidData,
            format!("unsupported version {}", version)));
    }
    let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let pool_size = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    let pool_start = 16;
    let pool_end = pool_start + pool_size;
    if bytes.len() < pool_end + count * 12 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "truncated"));
    }
    let pool = &bytes[pool_start..pool_end];
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let base = pool_end + i * 12;
        let key_off = u32::from_le_bytes([bytes[base], bytes[base+1], bytes[base+2], bytes[base+3]]) as usize;
        let key_len = u16::from_le_bytes([bytes[base+4], bytes[base+5]]) as usize;
        let kind = bytes[base+6];
        let is_bg = bytes[base+7] != 0;
        let r = bytes[base+8];
        let g = bytes[base+9];
        let b = bytes[base+10];
        let named = bytes[base+11];
        if key_off + key_len > pool.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "key out of pool"));
        }
        let key = std::str::from_utf8(&pool[key_off..key_off+key_len])
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad utf-8"))?
            .to_string();
        let color = match kind {
            KIND_RGB => Color::Rgb { r, g, b },
            KIND_NAMED => index_to_named(named),
            KIND_RESET => Color::Reset,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "bad kind")),
        };
        out.push(ThemeEntry { key, color, is_bg });
    }
    Ok(out)
}

pub fn write_file(path: &str, entries: &[ThemeEntry]) -> io::Result<()> {
    fs::write(path, &encode(entries))
}

pub fn read_file(path: &str) -> io::Result<Vec<ThemeEntry>> {
    decode(&fs::read(path)?)
}


#[allow(dead_code)]
pub fn parse_text(src: &str) -> Vec<ThemeEntry> {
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
            eprintln!("theme text line {}: missing '='", lineno + 1);
            continue;
        };
        let key_up = k.trim().to_uppercase();
        let full = if section.is_empty() { key_up } else { format!("{}_{}", section, key_up) };
        let is_bg = full.ends_with("_BG");
        if let Some(color) = parse_color(v.trim()) {
            entries.push(ThemeEntry { key: full, color, is_bg });
        } else {
            eprintln!("theme text line {}: bad color '{}'", lineno + 1, v.trim());
        }
    }
    entries
}

#[allow(dead_code)]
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
