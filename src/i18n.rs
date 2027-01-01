//! Multi-language i18n runtime.
//! Source: data/i18n/{en,zh}.txt → data/i18n.bin (TYI2 binary pool).
//! Runtime cost: one Relaxed atomic load + array index per access. No allocation.

use std::ops::Deref;
use std::sync::atomic::{AtomicU8, Ordering};

static BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/i18n.bin"));

const fn at(off: usize, len: usize) -> &'static str {
    unsafe {
        let ptr = BLOB.as_ptr().add(off);
        let slice = std::slice::from_raw_parts(ptr, len);
        std::str::from_utf8_unchecked(slice)
    }
}

pub static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0);

#[inline(always)]
pub fn set_lang(lang: u8) {
    ACTIVE_LANG.store(lang.min(1), Ordering::Relaxed);
}

#[inline(always)]
pub fn get_lang() -> u8 {
    ACTIVE_LANG.load(Ordering::Relaxed)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Msg(pub u16);

impl Msg {
    #[inline(always)]
    pub fn get(self) -> &'static str {
        let lang = ACTIVE_LANG.load(Ordering::Relaxed);
        if lang == 1 { TABLE_ZH[self.0 as usize] } else { TABLE_EN[self.0 as usize] }
    }
}

impl Deref for Msg {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str {
        self.get()
    }
}

impl AsRef<str> for Msg {
    #[inline(always)]
    fn as_ref(&self) -> &str {
        self.get()
    }
}

impl std::fmt::Display for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.get(), f)
    }
}

impl From<Msg> for String {
    #[inline]
    fn from(m: Msg) -> String {
        m.get().to_string()
    }
}

include!(concat!(env!("OUT_DIR"), "/i18n_ids.rs"));
