//! Git account vault with multi-layer black-box encryption + wizard UI state.

use std::fs;

fn vault_path() -> std::path::PathBuf { crate::paths::git_accounts() }
const MAGIC: &[u8; 4] = b"TYG1";
const PEPPER: &[u8] = b"tyed-git-vault-blackbox-v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GitAuthKind {
    SshKey,
    Token,
}

impl GitAuthKind {
    pub fn as_u8(self) -> u8 { if matches!(self, GitAuthKind::Token) { 1 } else { 0 } }
    pub fn from_u8(v: u8) -> Self { if v == 1 { GitAuthKind::Token } else { GitAuthKind::SshKey } }
    pub fn label(self) -> crate::i18n::Msg {
        match self {
            GitAuthKind::SshKey => crate::i18n::GIT_AUTH_SSH,
            GitAuthKind::Token => crate::i18n::GIT_AUTH_TOKEN,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RepoInfo {
    pub name: String,
    pub url: String,
    pub private: bool,
}

#[derive(Clone, Debug)]
pub struct GitAccount {
    pub id: u64,
    pub name: String,
    pub host: String,
    pub username: String,
    pub email: String,
    pub kind: GitAuthKind,
    pub secret: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GitPanelMode {
    List,
    Wizard,
    Repos,
}

pub struct GitWizard {
    pub step: usize,
    pub editing_index: Option<usize>,
    pub id: u64,
    pub name: String,
    pub host: String,
    pub username: String,
    pub email: String,
    pub kind: GitAuthKind,
    pub secret: String,
    pub buffer: String,
    pub cursor: usize,
}

impl GitWizard {
    pub fn total() -> usize { 6 }
    pub fn label(&self) -> crate::i18n::Msg {
        match self.step {
            0 => crate::i18n::GIT_FIELD_NAME,
            1 => crate::i18n::GIT_FIELD_HOST,
            2 => crate::i18n::GIT_FIELD_USER,
            3 => crate::i18n::GIT_FIELD_EMAIL,
            4 => crate::i18n::GIT_FIELD_AUTH,
            _ => crate::i18n::GIT_FIELD_SECRET,
        }
    }
    pub fn is_choice(&self) -> bool { self.step == 4 }
    pub fn load_buffer(&mut self) {
        self.buffer = match self.step {
            0 => self.name.clone(),
            1 => self.host.clone(),
            2 => self.username.clone(),
            3 => self.email.clone(),
            5 => self.secret.clone(),
            _ => String::new(),
        };
        self.cursor = self.buffer.chars().count();
    }
    pub fn commit_buffer(&mut self) {
        let b = std::mem::take(&mut self.buffer);
        match self.step {
            0 => self.name = b,
            1 => self.host = b,
            2 => self.username = b,
            3 => self.email = b,
            5 => self.secret = b,
            _ => {}
        }
    }
}

pub struct GitStore {
    pub accounts: Vec<GitAccount>,
    pub active: usize,
    pub selected: usize,
    pub scroll: usize,
    pub mode: GitPanelMode,
    pub wizard: Option<GitWizard>,
    pub repos: Vec<RepoInfo>,
    pub repo_selected: usize,
    pub repo_scroll: usize,
    pub repos_loading: bool,
    pub repos_error: Option<String>,
    pub next_id: u64,
    pub decrypt_ok: bool,
}

impl GitStore {
    pub fn load() -> Self {
        let mut store = Self {
            accounts: Vec::new(),
            active: 0,
            selected: 0,
            scroll: 0,
            mode: GitPanelMode::List,
            wizard: None,
            repos: Vec::new(),
            repo_selected: 0,
            repo_scroll: 0,
            repos_loading: false,
            repos_error: None,
            next_id: 1,
            decrypt_ok: true,
        };
        if vault_path().exists() {
            match fs::read(vault_path()) {
                Ok(bytes) => {
                    if !store.decode_vault(&bytes) {
                        store.decrypt_ok = false;
                        store.accounts.clear();
                    }
                }
                Err(_) => { store.decrypt_ok = false; }
            }
        }
        store
    }

    pub fn active_account(&self) -> Option<&GitAccount> {
        self.accounts.get(self.active)
    }

    pub fn save(&self) {
        if let Some(parent) = vault_path().parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(vault_path(), self.encode_vault());
    }

    pub fn start_wizard_new(&mut self) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let mut w = GitWizard {
            step: 0,
            editing_index: None,
            id,
            name: String::new(),
            host: "github.com".to_string(),
            username: String::new(),
            email: String::new(),
            kind: GitAuthKind::SshKey,
            secret: String::new(),
            buffer: String::new(),
            cursor: 0,
        };
        w.load_buffer();
        self.wizard = Some(w);
        self.mode = GitPanelMode::Wizard;
    }

    pub fn start_wizard_edit(&mut self) {
        if let Some(acc) = self.accounts.get(self.selected) {
            let mut w = GitWizard {
                step: 0,
                editing_index: Some(self.selected),
                id: acc.id,
                name: acc.name.clone(),
                host: acc.host.clone(),
                username: acc.username.clone(),
                email: acc.email.clone(),
                kind: acc.kind,
                secret: acc.secret.clone(),
                buffer: String::new(),
                cursor: 0,
            };
            w.load_buffer();
            self.wizard = Some(w);
            self.mode = GitPanelMode::Wizard;
        }
    }

    pub fn wizard_advance(&mut self) -> Result<(), &'static str> {
        let Some(w) = self.wizard.as_mut() else { return Ok(()); };
        if !w.is_choice() { w.commit_buffer(); }
        if w.step == 0 && w.name.trim().is_empty() {
            w.load_buffer();
            return Err("name");
        }
        if w.step + 1 >= GitWizard::total() {
            let acc = GitAccount {
                id: w.id,
                name: w.name.trim().to_string(),
                host: w.host.trim().to_string(),
                username: w.username.trim().to_string(),
                email: w.email.trim().to_string(),
                kind: w.kind,
                secret: w.secret.clone(),
            };
            let editing = w.editing_index;
            self.wizard = None;
            self.mode = GitPanelMode::List;
            if let Some(idx) = editing {
                if idx < self.accounts.len() { self.accounts[idx] = acc; }
                else { self.accounts.push(acc); }
            } else {
                self.accounts.push(acc);
            }
            self.active = self.active.min(self.accounts.len().saturating_sub(1));
            self.selected = self.selected.min(self.accounts.len().saturating_sub(1));
            self.save();
        } else if let Some(w) = self.wizard.as_mut() {
            w.step += 1;
            w.load_buffer();
        }
        Ok(())
    }

    pub fn wizard_back(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            if !w.is_choice() { w.commit_buffer(); }
            if w.step > 0 {
                w.step -= 1;
                w.load_buffer();
            } else {
                self.wizard = None;
                self.mode = GitPanelMode::List;
            }
        }
    }

    pub fn wizard_cancel(&mut self) {
        self.wizard = None;
        self.mode = GitPanelMode::List;
    }

    pub fn wizard_toggle_choice(&mut self) {
        if let Some(w) = self.wizard.as_mut() {
            if w.is_choice() {
                w.kind = match w.kind {
                    GitAuthKind::SshKey => GitAuthKind::Token,
                    GitAuthKind::Token => GitAuthKind::SshKey,
                };
            }
        }
    }

    pub fn delete_account(&mut self, idx: usize) {
        if idx >= self.accounts.len() { return; }
        self.accounts.remove(idx);
        if self.active >= self.accounts.len() {
            self.active = self.accounts.len().saturating_sub(1);
        }
        if self.selected >= self.accounts.len() {
            self.selected = self.accounts.len().saturating_sub(1);
        }
        self.save();
    }

    pub fn activate_selected(&mut self) {
        if self.selected < self.accounts.len() {
            self.active = self.selected;
            self.save();
        }
    }

    // ===== 加密存储（原样保留） =====
    fn encode_vault(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(1u8);
        out.push(0u8);
        out.extend_from_slice(&(self.accounts.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.active as u16).to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        for acc in &self.accounts {
            let mut payload = Vec::new();
            encode_str(&mut payload, &acc.name);
            encode_str(&mut payload, &acc.host);
            encode_str(&mut payload, &acc.username);
            encode_str(&mut payload, &acc.email);
            payload.push(acc.kind.as_u8());
            encode_str(&mut payload, &acc.secret);
            let nonce = derive_nonce(acc.id);
            let master = machine_master();
            let key1 = derive_key(&master, b"inner", acc.id, &nonce);
            let key2 = derive_key(&master, b"outer", acc.id, &nonce);
            let mut ct = payload.clone();
            chacha20_xor(&mut ct, &key1, &nonce);
            chacha20_xor(&mut ct, &key2, &nonce);
            let tag = compute_tag(&master, acc.id, &nonce, &ct);
            out.extend_from_slice(&acc.id.to_le_bytes());
            out.extend_from_slice(&nonce);
            out.extend_from_slice(&tag);
            out.extend_from_slice(&(ct.len() as u32).to_le_bytes());
            out.extend_from_slice(&ct);
        }
        out
    }

    fn decode_vault(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() < 18 || &bytes[0..4] != MAGIC { return false; }
        let count = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
        let active = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        let next_id = u64::from_le_bytes([
            bytes[10], bytes[11], bytes[12], bytes[13],
            bytes[14], bytes[15], bytes[16], bytes[17],
        ]);
        let mut pos = 18usize;
        let master = machine_master();
        let mut accounts = Vec::with_capacity(count);
        for _ in 0..count {
            if pos + 8 + 12 + 16 + 4 > bytes.len() { return false; }
            let id = u64::from_le_bytes([
                bytes[pos], bytes[pos+1], bytes[pos+2], bytes[pos+3],
                bytes[pos+4], bytes[pos+5], bytes[pos+6], bytes[pos+7],
            ]);
            pos += 8;
            let mut nonce = [0u8; 12];
            nonce.copy_from_slice(&bytes[pos..pos+12]);
            pos += 12;
            let mut tag = [0u8; 16];
            tag.copy_from_slice(&bytes[pos..pos+16]);
            pos += 16;
            let ct_len = u32::from_le_bytes([bytes[pos], bytes[pos+1], bytes[pos+2], bytes[pos+3]]) as usize;
            pos += 4;
            if pos + ct_len > bytes.len() { return false; }
            let ct = &bytes[pos..pos+ct_len];
            pos += ct_len;
            let expected = compute_tag(&master, id, &nonce, ct);
            if expected != tag { return false; }
            let key1 = derive_key(&master, b"inner", id, &nonce);
            let key2 = derive_key(&master, b"outer", id, &nonce);
            let mut pt = ct.to_vec();
            chacha20_xor(&mut pt, &key2, &nonce);
            chacha20_xor(&mut pt, &key1, &nonce);
            let mut p = 0usize;
            let name = match decode_str(&pt, &mut p) { Some(s) => s, None => return false };
            let host = match decode_str(&pt, &mut p) { Some(s) => s, None => return false };
            let username = match decode_str(&pt, &mut p) { Some(s) => s, None => return false };
            let email = match decode_str(&pt, &mut p) { Some(s) => s, None => return false };
            if p >= pt.len() { return false; }
            let kind = GitAuthKind::from_u8(pt[p]);
            p += 1;
            let secret = match decode_str(&pt, &mut p) { Some(s) => s, None => return false };
            accounts.push(GitAccount { id, name, host, username, email, kind, secret });
        }
        self.accounts = accounts;
        self.active = active.min(self.accounts.len().saturating_sub(1));
        self.selected = 0;
        self.next_id = next_id.max(self.accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1);
        true
    }
}

fn encode_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn decode_str(bytes: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 4 > bytes.len() { return None; }
    let len = u32::from_le_bytes([bytes[*pos], bytes[*pos+1], bytes[*pos+2], bytes[*pos+3]]) as usize;
    *pos += 4;
    if *pos + len > bytes.len() { return None; }
    let s = String::from_utf8(bytes[*pos..*pos+len].to_vec()).ok()?;
    *pos += len;
    Some(s)
}

fn machine_master() -> [u8; 32] {
    let mut seed = Vec::new();
    seed.extend_from_slice(PEPPER);
    if let Ok(mid) = fs::read_to_string("/etc/machine-id") {
        seed.extend_from_slice(mid.trim().as_bytes());
    }
    if let Ok(h) = std::env::var("HOSTNAME") { seed.extend_from_slice(h.as_bytes()); }
    if let Ok(u) = std::env::var("USER") { seed.extend_from_slice(u.as_bytes()); }
    if let Ok(u) = std::env::var("USERNAME") { seed.extend_from_slice(u.as_bytes()); }
    if let Ok(h) = std::env::var("COMPUTERNAME") { seed.extend_from_slice(h.as_bytes()); }
    sha256(&seed)
}

fn derive_nonce(id: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    let h = sha256(&{
        let mut v = Vec::new();
        v.extend_from_slice(b"tyed-nonce-v1");
        v.extend_from_slice(&id.to_le_bytes());
        v
    });
    n.copy_from_slice(&h[..12]);
    n
}

fn derive_key(master: &[u8; 32], domain: &[u8], id: u64, nonce: &[u8; 12]) -> [u8; 32] {
    let mut v = Vec::new();
    v.extend_from_slice(master);
    v.extend_from_slice(domain);
    v.extend_from_slice(&id.to_le_bytes());
    v.extend_from_slice(nonce);
    sha256(&v)
}

fn compute_tag(master: &[u8; 32], id: u64, nonce: &[u8; 12], ct: &[u8]) -> [u8; 16] {
    let mut v = Vec::new();
    v.extend_from_slice(master);
    v.extend_from_slice(b"tag");
    v.extend_from_slice(&id.to_le_bytes());
    v.extend_from_slice(nonce);
    v.extend_from_slice(ct);
    let h = sha256(&v);
    let mut t = [0u8; 16];
    t.copy_from_slice(&h[..16]);
    t
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,
        0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 { msg.push(0); }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]);
        }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(temp1);
            d = c; c = b; b = a; a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 { out[i*4..i*4+4].copy_from_slice(&h[i].to_be_bytes()); }
    out
}

fn chacha20_xor(data: &mut [u8], key: &[u8; 32], nonce: &[u8; 12]) {
    let mut counter: u32 = 0;
    for chunk in data.chunks_mut(64) {
        let block = chacha20_block(key, nonce, counter);
        counter = counter.wrapping_add(1);
        for (b, k) in chunk.iter_mut().zip(block.iter()) { *b ^= *k; }
    }
}

fn chacha20_block(key: &[u8; 32], nonce: &[u8; 12], counter: u32) -> [u8; 64] {
    let mut state = [0u32; 16];
    state[0] = 0x61707865; state[1] = 0x3320646e;
    state[2] = 0x79622d32; state[3] = 0x6b206574;
    for i in 0..8 {
        state[4+i] = u32::from_le_bytes([key[i*4], key[i*4+1], key[i*4+2], key[i*4+3]]);
    }
    state[12] = counter;
    state[13] = u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]);
    state[14] = u32::from_le_bytes([nonce[4], nonce[5], nonce[6], nonce[7]]);
    state[15] = u32::from_le_bytes([nonce[8], nonce[9], nonce[10], nonce[11]]);
    let mut x = state;
    for _ in 0..10 {
        quarter(&mut x, 0, 4, 8, 12); quarter(&mut x, 1, 5, 9, 13);
        quarter(&mut x, 2, 6, 10, 14); quarter(&mut x, 3, 7, 11, 15);
        quarter(&mut x, 0, 5, 10, 15); quarter(&mut x, 1, 6, 11, 12);
        quarter(&mut x, 2, 7, 8, 13); quarter(&mut x, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let v = x[i].wrapping_add(state[i]);
        out[i*4..i*4+4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn quarter(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    x[a] = x[a].wrapping_add(x[b]); x[d] ^= x[a]; x[d] = x[d].rotate_left(16);
    x[c] = x[c].wrapping_add(x[d]); x[b] ^= x[c]; x[b] = x[b].rotate_left(12);
    x[a] = x[a].wrapping_add(x[b]); x[d] ^= x[a]; x[d] = x[d].rotate_left(8);
    x[c] = x[c].wrapping_add(x[d]); x[b] ^= x[c]; x[b] = x[b].rotate_left(7);
}
