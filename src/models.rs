//! Model packs: the `.hushmodel` format, verified install and uninstall, the directory index,
//! and how the app picks its reader. Pure logic, no network and no UI.
//!
//! A pack is a zip with `model.json` plus the payload files it lists. Installing checks the
//! app version, the engine, every file's sha256 and size, then unpacks into a temp folder and
//! renames it to `<models>/<id>/<version>/`.
use crate::store::State;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// Version of this app, compared with a pack's `min_app_version`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Engines this build can run. A pack naming any other engine is refused.
/// "apple-vision" needs no files: it only selects the built-in Apple Vision reader.
pub const SUPPORTED_ENGINES: &[&str] = &["cactus-vision", "apple-vision"];
pub const ROLES: &[&str] = &["reader", "checker"];
pub const MANIFEST_NAME: &str = "model.json";
pub const PACK_EXT: &str = "hushmodel";
/// Refuse anything bigger than this inside a pack (guards memory).
const MAX_FILE: u64 = 2 << 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub sha256: String,
    pub size: u64,
}

/// `model.json` inside a pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    /// "reader" (finds text on screen) or "checker" (second opinion on what is private).
    pub role: String,
    pub engine: String,
    #[serde(default)]
    pub files: Vec<FileEntry>,
    #[serde(default)]
    pub min_app_version: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub source_url: String,
}

/// Why a pack could not be used. `Display` is written for the user.
#[derive(Debug, PartialEq)]
pub enum ModelError {
    NotAPack(String),
    BadManifest(String),
    UnknownEngine(String),
    UnknownRole(String),
    NeedsNewerApp { name: String, needs: String },
    Missing(String),
    Corrupt(String),
    Io(String),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::NotAPack(m) => write!(f, "This is not a Hush model file ({m})."),
            ModelError::BadManifest(m) => write!(f, "This model file is damaged ({m})."),
            ModelError::UnknownEngine(e) => write!(f, "This model needs the “{e}” engine, which this version of Hush doesn't have. Update Hush and try again."),
            ModelError::UnknownRole(r) => write!(f, "This model has a role (“{r}”) that this version of Hush doesn't know. Update Hush and try again."),
            ModelError::NeedsNewerApp { name, needs } => write!(f, "{name} needs Hush {needs} or newer (this is Hush {APP_VERSION}). Update Hush and try again."),
            ModelError::Missing(n) => write!(f, "This model file is incomplete: “{n}” is missing."),
            ModelError::Corrupt(n) => write!(f, "“{n}” did not match its checksum. The download is damaged; nothing was installed."),
            ModelError::Io(m) => write!(f, "Could not install the model: {m}"),
        }
    }
}

impl std::error::Error for ModelError {}

fn io(e: std::io::Error) -> ModelError {
    ModelError::Io(e.to_string())
}

// ---------------------------------------------------------------- sha256

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let whole = data.len() - data.len() % 64;
    let mut tail = data[whole..].to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in data[..whole].chunks(64).chain(tail.chunks(64)) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let t1 = hh
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add((a & b) ^ (a & c) ^ (b & c));
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

// ---------------------------------------------------------------- versions

/// "1.2.3" -> [1,2,3]. Missing parts count as 0; anything non-numeric is an error.
pub fn parse_version(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    if v.is_empty() {
        return None;
    }
    v.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// True when `a` is newer than `b`.
pub fn version_gt(a: &[u64], b: &[u64]) -> bool {
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

fn safe_component(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn safe_file_name(s: &str) -> bool {
    safe_component(s) && s != MANIFEST_NAME
}

impl Manifest {
    pub fn parse(json: &[u8]) -> Result<Manifest, ModelError> {
        serde_json::from_slice(json).map_err(|e| ModelError::BadManifest(e.to_string()))
    }

    /// Checks everything that does not need the payload: ids, role, engine, app version, file list.
    pub fn validate(&self) -> Result<(), ModelError> {
        let bad = |m: &str| ModelError::BadManifest(m.to_string());
        if !safe_component(&self.id) {
            return Err(bad("bad id"));
        }
        if !safe_component(&self.version) || parse_version(&self.version).is_none() {
            return Err(bad("bad version"));
        }
        if self.name.trim().is_empty() {
            return Err(bad("no name"));
        }
        if !ROLES.contains(&self.role.as_str()) {
            return Err(ModelError::UnknownRole(self.role.clone()));
        }
        if !SUPPORTED_ENGINES.contains(&self.engine.as_str()) {
            return Err(ModelError::UnknownEngine(self.engine.clone()));
        }
        if !self.min_app_version.is_empty() {
            let need = parse_version(&self.min_app_version).ok_or_else(|| bad("bad min_app_version"))?;
            let have = parse_version(APP_VERSION).unwrap_or_default();
            if version_gt(&need, &have) {
                return Err(ModelError::NeedsNewerApp { name: self.name.clone(), needs: self.min_app_version.clone() });
            }
        }
        let mut seen = std::collections::HashSet::new();
        for f in &self.files {
            if !safe_file_name(&f.name) || !seen.insert(f.name.as_str()) {
                return Err(bad("bad file name"));
            }
            if f.sha256.len() != 64 || !f.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(bad("bad sha256"));
            }
            if f.size > MAX_FILE {
                return Err(bad("file too large"));
            }
        }
        if self.engine != "apple-vision" && self.files.is_empty() {
            return Err(bad("no files"));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- zip (stored + deflate, no zip64)

struct ZipEntry {
    method: u16,
    csize: usize,
    usize_: usize,
    offset: usize,
}

pub struct Zip<'a> {
    data: &'a [u8],
    entries: HashMap<String, ZipEntry>,
}

fn u16le(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
fn u32le(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

impl<'a> Zip<'a> {
    pub fn open(data: &'a [u8]) -> Result<Zip<'a>, ModelError> {
        let bad = || ModelError::NotAPack("not a zip archive".into());
        if data.len() < 22 || u32le(data, 0) != Some(0x0403_4b50) {
            return Err(bad());
        }
        let lo = data.len().saturating_sub(22 + 65535);
        let eocd = (lo..=data.len() - 22).rev().find(|&i| u32le(data, i) == Some(0x0605_4b50)).ok_or_else(bad)?;
        let count = u16le(data, eocd + 10).ok_or_else(bad)? as usize;
        let mut at = u32le(data, eocd + 16).ok_or_else(bad)? as usize;
        let mut entries = HashMap::new();
        for _ in 0..count {
            if u32le(data, at) != Some(0x0201_4b50) {
                return Err(bad());
            }
            let method = u16le(data, at + 10).ok_or_else(bad)?;
            let csize = u32le(data, at + 20).ok_or_else(bad)?;
            let usz = u32le(data, at + 24).ok_or_else(bad)?;
            let (n, m, k) = (u16le(data, at + 28).ok_or_else(bad)? as usize, u16le(data, at + 30).ok_or_else(bad)? as usize, u16le(data, at + 32).ok_or_else(bad)? as usize);
            let offset = u32le(data, at + 42).ok_or_else(bad)?;
            if csize == u32::MAX || usz == u32::MAX || offset == u32::MAX {
                return Err(ModelError::NotAPack("zip64 is not supported".into()));
            }
            let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + n).ok_or_else(bad)?).into_owned();
            if entries.insert(name, ZipEntry { method, csize: csize as usize, usize_: usize_of(usz), offset: offset as usize }).is_some() {
                return Err(ModelError::NotAPack("duplicate file in archive".into()));
            }
            at += 46 + n + m + k;
        }
        Ok(Zip { data, entries })
    }

    /// Contents of `name`, refusing anything that would unpack larger than `limit` bytes.
    pub fn read(&self, name: &str, limit: u64) -> Result<Vec<u8>, ModelError> {
        let e = self.entries.get(name).ok_or_else(|| ModelError::Missing(name.to_string()))?;
        let bad = || ModelError::NotAPack("damaged archive".into());
        if e.usize_ as u64 > limit {
            return Err(ModelError::Corrupt(name.to_string()));
        }
        let at = e.offset;
        if u32le(self.data, at) != Some(0x0403_4b50) {
            return Err(bad());
        }
        let start = at + 30 + u16le(self.data, at + 26).ok_or_else(bad)? as usize + u16le(self.data, at + 28).ok_or_else(bad)? as usize;
        let raw = self.data.get(start..start + e.csize).ok_or_else(bad)?;
        let out = match e.method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.usize_.max(1)).map_err(|_| bad())?,
            m => return Err(ModelError::NotAPack(format!("unsupported zip method {m}"))),
        };
        if out.len() != e.usize_ {
            return Err(bad());
        }
        Ok(out)
    }
}

fn usize_of(v: u32) -> usize {
    v as usize
}

// ---------------------------------------------------------------- verify and install

/// A pack that passed every check, with its payload in memory.
pub struct VerifiedPack {
    pub manifest: Manifest,
    pub manifest_json: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
}

/// Parse and fully verify a pack: manifest rules, then size and sha256 of every file.
/// Nothing touches the disk.
pub fn verify_pack(bytes: &[u8]) -> Result<VerifiedPack, ModelError> {
    let zip = Zip::open(bytes)?;
    let manifest_json = zip.read(MANIFEST_NAME, 1 << 20).map_err(|e| match e {
        ModelError::Missing(_) => ModelError::NotAPack("no model.json inside".into()),
        e => e,
    })?;
    let manifest = Manifest::parse(&manifest_json)?;
    manifest.validate()?;
    let mut files = Vec::new();
    for f in &manifest.files {
        let data = zip.read(&f.name, f.size)?;
        if data.len() as u64 != f.size || !sha256_hex(&data).eq_ignore_ascii_case(&f.sha256) {
            return Err(ModelError::Corrupt(f.name.clone()));
        }
        files.push((f.name.clone(), data));
    }
    Ok(VerifiedPack { manifest, manifest_json, files })
}

/// Where models live: `models/` next to the state file (`~/Library/Application Support/Hush/models`).
pub fn root_for(state_path: &Path) -> PathBuf {
    state_path.parent().map(|p| p.join("models")).unwrap_or_else(|| PathBuf::from("models"))
}

pub fn model_dir(root: &Path, id: &str, version: &str) -> PathBuf {
    root.join(id).join(version)
}

/// Verify `bytes` and unpack into `<root>/<id>/<version>/`. The folder appears all at once
/// (temp folder, then rename); a failure leaves nothing behind. Replaces the same version.
pub fn install(bytes: &[u8], root: &Path) -> Result<Manifest, ModelError> {
    let pack = verify_pack(bytes)?;
    let m = &pack.manifest;
    std::fs::create_dir_all(root.join(&m.id)).map_err(io)?;
    let tmp = root.join(format!(".incoming-{}-{}", m.id, std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&tmp)?;
        for (name, data) in &pack.files {
            std::fs::write(tmp.join(name), data)?;
        }
        std::fs::write(tmp.join(MANIFEST_NAME), &pack.manifest_json)
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(io(e));
    }
    let dest = model_dir(root, &m.id, &m.version);
    let old = root.join(format!(".old-{}-{}", m.id, std::process::id()));
    let _ = std::fs::remove_dir_all(&old);
    let had_old = dest.exists() && std::fs::rename(&dest, &old).is_ok();
    if let Err(e) = std::fs::rename(&tmp, &dest) {
        if had_old {
            let _ = std::fs::rename(&old, &dest);
        }
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(io(e));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(pack.manifest)
}

/// `install`, then record it in `state`: one entry per id (older versions are deleted),
/// and it becomes the active model for its role when that role has none or already used this id.
pub fn install_into(bytes: &[u8], root: &Path, state: &mut State) -> Result<Manifest, ModelError> {
    let m = install(bytes, root)?;
    for old in state.models.installed.iter().filter(|i| i.id == m.id && i.version != m.version) {
        let _ = std::fs::remove_dir_all(model_dir(root, &old.id, &old.version));
    }
    state.models.installed.retain(|i| i.id != m.id);
    state.models.installed.push(crate::store::InstalledModel {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        role: m.role.clone(),
        engine: m.engine.clone(),
    });
    let cur = state.models.active.get(&m.role).cloned();
    if cur.is_none_or(|c| c == m.id || !state.models.installed.iter().any(|i| i.id == c)) {
        state.models.active.insert(m.role.clone(), m.id.clone());
    }
    Ok(m)
}

/// Delete a model's folder (every version) and forget it. If it was active, another installed
/// model of the same role takes over, or the role is left empty.
pub fn uninstall(root: &Path, state: &mut State, id: &str) -> Result<(), ModelError> {
    if !safe_component(id) {
        return Err(ModelError::BadManifest("bad id".into()));
    }
    let dir = root.join(id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(io)?;
    }
    state.models.installed.retain(|i| i.id != id);
    let roles: Vec<String> = state.models.active.iter().filter(|(_, v)| v.as_str() == id).map(|(r, _)| r.clone()).collect();
    for r in roles {
        match state.models.installed.iter().find(|i| i.role == r) {
            Some(next) => state.models.active.insert(r, next.id.clone()),
            None => state.models.active.remove(&r),
        };
    }
    Ok(())
}

/// The reader the app should start with.
#[derive(Clone, Debug, PartialEq)]
pub struct ReaderChoice {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub dir: PathBuf,
    /// Payload files, in `model.json` order (empty for "apple-vision").
    pub files: Vec<PathBuf>,
}

/// The active installed reader, if it is still on disk and intact (files present, sizes match).
pub fn active_reader(state: &State, root: &Path) -> Option<ReaderChoice> {
    let id = state.models.active.get("reader")?;
    let inst = state.models.installed.iter().find(|i| &i.id == id && i.role == "reader")?;
    let dir = model_dir(root, &inst.id, &inst.version);
    let m = Manifest::parse(&std::fs::read(dir.join(MANIFEST_NAME)).ok()?).ok()?;
    m.validate().ok()?;
    let files: Vec<PathBuf> = m.files.iter().map(|f| dir.join(&f.name)).collect();
    for (p, f) in files.iter().zip(&m.files) {
        if std::fs::metadata(p).ok()?.len() != f.size {
            return None;
        }
    }
    Some(ReaderChoice { id: m.id, name: m.name, engine: m.engine, dir, files })
}

// ---------------------------------------------------------------- directory index

/// Where the index sits under the directory's base URL.
pub const INDEX_PATH: &str = "models/index.json";

/// One pack in the directory (`site/models/index.json`). Unknown fields are ignored, so the
/// index can grow without breaking old apps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    pub role: String,
    pub version: String,
    /// Absolute, or relative to the directory's base URL.
    pub url: String,
    /// sha256 of the `.hushmodel` file itself.
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub description: String,
    /// Optional hints so the app can hide packs it cannot use.
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub min_app_version: Option<String>,
    // optional benchmark numbers
    #[serde(default)]
    pub recall: Option<f64>,
    #[serde(default)]
    pub false_blurs: Option<f64>,
    #[serde(default)]
    pub median_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub models: Vec<IndexEntry>,
}

pub fn parse_index(json: &[u8]) -> Result<Index, String> {
    let ix: Index = serde_json::from_slice(json).map_err(|e| format!("the model list is not valid ({e})"))?;
    for m in &ix.models {
        if !safe_component(&m.id) || m.url.is_empty() || m.sha256.len() != 64 {
            return Err(format!("the model list has a bad entry ({})", m.id));
        }
    }
    Ok(ix)
}

impl IndexEntry {
    /// False for packs this build could never install (unknown engine, needs a newer app).
    pub fn usable(&self) -> bool {
        if self.engine.as_deref().is_some_and(|e| !SUPPORTED_ENGINES.contains(&e)) || !ROLES.contains(&self.role.as_str()) {
            return false;
        }
        match self.min_app_version.as_deref().and_then(parse_version) {
            Some(need) => !version_gt(&need, &parse_version(APP_VERSION).unwrap_or_default()),
            None => true,
        }
    }

    /// Size for display, like "22 MB".
    pub fn size_label(&self) -> String {
        size_label(self.size)
    }
}

pub fn size_label(bytes: u64) -> String {
    format!("{} MB", (bytes as f64 / 1_000_000.0).round().max(1.0))
}

/// Join a possibly relative `url` onto `base`.
pub fn resolve_url(base: &str, url: &str) -> String {
    if url.contains("://") {
        url.to_string()
    } else {
        format!("{}/{}", base.trim_end_matches('/'), url.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veil-models-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn crc32(d: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in d {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    }

    /// Build a zip. `deflate` stores the entry with deflate instead of "stored".
    fn zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let comp = if deflate { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
            let method: u16 = if deflate { 8 } else { 0 };
            let off = out.len() as u32;
            let crc = crc32(data);
            let hdr = |sig: u32, out: &mut Vec<u8>, central: bool| {
                out.extend(sig.to_le_bytes());
                if central {
                    out.extend(20u16.to_le_bytes());
                }
                out.extend(20u16.to_le_bytes());
                out.extend(0u16.to_le_bytes());
                out.extend(method.to_le_bytes());
                out.extend([0u8; 4]);
                out.extend(crc.to_le_bytes());
                out.extend((comp.len() as u32).to_le_bytes());
                out.extend((data.len() as u32).to_le_bytes());
                out.extend((name.len() as u16).to_le_bytes());
                out.extend(0u16.to_le_bytes());
                if central {
                    out.extend([0u8; 10]);
                    out.extend(off.to_le_bytes());
                }
                out.extend(name.as_bytes());
            };
            hdr(0x0403_4b50, &mut out, false);
            out.extend(&comp);
            hdr(0x0201_4b50, &mut central, true);
        }
        let cd = out.len() as u32;
        out.extend(&central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(cd.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    fn manifest(payload: &[u8]) -> Manifest {
        Manifest {
            id: "mirage".into(),
            name: "Mirage 1".into(),
            version: "1.0.0".into(),
            role: "reader".into(),
            engine: "cactus-vision".into(),
            files: vec![FileEntry { name: "mirage.cact".into(), sha256: sha256_hex(payload), size: payload.len() as u64 }],
            min_app_version: "0.1.0".into(),
            license: "Apache-2.0".into(),
            source_url: "https://example.com".into(),
        }
    }

    fn pack(m: &Manifest, payload: &[u8], deflate: bool) -> Vec<u8> {
        zip(&[("model.json", &serde_json::to_vec(m).unwrap()), ("mirage.cact", payload)], deflate)
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(sha256_hex(&long), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }

    #[test]
    fn pack_parses_and_verifies_stored_and_deflated() {
        let payload = b"hello model weights ".repeat(500);
        let m = manifest(&payload);
        for deflate in [false, true] {
            let p = verify_pack(&pack(&m, &payload, deflate)).unwrap();
            assert_eq!(p.manifest, m);
            assert_eq!(p.files[0].1, payload);
        }
    }

    #[test]
    fn bad_sha_is_rejected_and_nothing_installed() {
        let payload = b"weights".to_vec();
        let mut m = manifest(&payload);
        m.files[0].sha256 = sha256_hex(b"something else");
        let root = tmp("badsha");
        let err = install(&pack(&m, &payload, false), &root).unwrap_err();
        assert_eq!(err, ModelError::Corrupt("mirage.cact".into()));
        assert!(err.to_string().contains("nothing was installed"));
        assert!(!root.join("mirage").join("1.0.0").exists());
        // a tampered payload with an honest manifest fails too
        let good = manifest(b"weights");
        assert!(matches!(verify_pack(&pack(&good, b"weightz", false)), Err(ModelError::Corrupt(_))));
    }

    #[test]
    fn rejects_garbage_missing_manifest_and_missing_file() {
        assert!(matches!(verify_pack(b"not a zip at all, definitely not"), Err(ModelError::NotAPack(_))));
        assert!(matches!(verify_pack(&zip(&[("other.txt", b"x")], false)), Err(ModelError::NotAPack(_))));
        let m = manifest(b"w");
        let z = zip(&[("model.json", &serde_json::to_vec(&m).unwrap())], false);
        assert_eq!(verify_pack(&z).err(), Some(ModelError::Missing("mirage.cact".into())));
    }

    #[test]
    fn unsafe_names_are_rejected() {
        let mut m = manifest(b"w");
        m.files[0].name = "../evil".into();
        assert!(matches!(verify_pack(&zip(&[("model.json", &serde_json::to_vec(&m).unwrap()), ("../evil", b"w")], false)), Err(ModelError::BadManifest(_))));
        let mut m = manifest(b"w");
        m.id = "../x".into();
        assert!(matches!(m.validate(), Err(ModelError::BadManifest(_))));
    }

    #[test]
    fn min_app_version_and_engine_are_enforced() {
        let mut m = manifest(b"w");
        m.min_app_version = "99.0.0".into();
        let e = verify_pack(&pack(&m, b"w", false)).err().unwrap();
        assert!(matches!(e, ModelError::NeedsNewerApp { .. }));
        assert!(e.to_string().contains("needs Hush 99.0.0 or newer"));
        let mut m = manifest(b"w");
        m.engine = "cactus-text-v9".into();
        let e = verify_pack(&pack(&m, b"w", false)).err().unwrap();
        assert_eq!(e, ModelError::UnknownEngine("cactus-text-v9".into()));
        assert!(e.to_string().contains("cactus-text-v9"));
        let mut m = manifest(b"w");
        m.min_app_version = "0.1".into(); // shorter forms compare fine
        assert!(m.validate().is_ok());
        assert!(version_gt(&[0, 2], &[0, 1, 9]) && !version_gt(&[1], &[1, 0, 0]));
    }

    #[test]
    fn atomic_install_and_uninstall() {
        let root = tmp("install");
        let payload = b"weights weights".to_vec();
        let m = manifest(&payload);
        let mut st = State::default();
        let got = install_into(&pack(&m, &payload, true), &root, &mut st).unwrap();
        assert_eq!(got.id, "mirage");
        let dir = root.join("mirage/1.0.0");
        assert_eq!(std::fs::read(dir.join("mirage.cact")).unwrap(), payload);
        assert!(dir.join("model.json").exists());
        // no temp folders left behind
        let left: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, vec!["mirage".to_string()]);
        assert_eq!(st.models.active.get("reader").map(String::as_str), Some("mirage"));
        let r = active_reader(&st, &root).unwrap();
        assert_eq!(r.files, vec![dir.join("mirage.cact")]);
        // reinstalling the same version works; a new version replaces the old folder
        install_into(&pack(&m, &payload, false), &root, &mut st).unwrap();
        let mut m2 = manifest(b"v2");
        m2.version = "1.1.0".into();
        install_into(&pack(&m2, b"v2", false), &root, &mut st).unwrap();
        assert!(!dir.exists() && root.join("mirage/1.1.0/mirage.cact").exists());
        assert_eq!(st.models.installed.len(), 1);
        // a damaged install is not offered as the reader
        std::fs::write(root.join("mirage/1.1.0/mirage.cact"), b"x").unwrap();
        assert!(active_reader(&st, &root).is_none());
        uninstall(&root, &mut st, "mirage").unwrap();
        assert!(!root.join("mirage").exists());
        assert!(st.models.installed.is_empty() && st.models.active.is_empty());
        assert!(uninstall(&root, &mut st, "../x").is_err());
    }

    #[test]
    fn apple_vision_pack_needs_no_files() {
        let m = Manifest {
            id: "apple-vision".into(),
            name: "Apple Vision".into(),
            version: "1".into(),
            role: "reader".into(),
            engine: "apple-vision".into(),
            files: vec![],
            min_app_version: "0.1.0".into(),
            license: String::new(),
            source_url: String::new(),
        };
        let root = tmp("av");
        let mut st = State::default();
        install_into(&zip(&[("model.json", &serde_json::to_vec(&m).unwrap())], false), &root, &mut st).unwrap();
        let r = active_reader(&st, &root).unwrap();
        assert_eq!((r.engine.as_str(), r.files.len()), ("apple-vision", 0));
    }

    #[test]
    fn uninstall_hands_active_role_to_another_model() {
        let root = tmp("handoff");
        let mut st = State::default();
        let a = manifest(b"a");
        install_into(&pack(&a, b"a", false), &root, &mut st).unwrap();
        let mut b = manifest(b"b");
        b.id = "other".into();
        install_into(&pack(&b, b"b", false), &root, &mut st).unwrap();
        assert_eq!(st.models.active["reader"], "mirage", "first install stays active");
        uninstall(&root, &mut st, "mirage").unwrap();
        assert_eq!(st.models.active["reader"], "other");
    }

    /// If `scripts/bundle.sh` has produced packs, each must verify (real `zip` output, real sha256s).
    #[test]
    fn built_packs_verify() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/models");
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().extension().is_some_and(|x| x == PACK_EXT) {
                let p = verify_pack(&std::fs::read(e.path()).unwrap()).unwrap_or_else(|e| panic!("{e}"));
                assert_eq!(p.manifest.engine, "cactus-vision");
            }
        }
    }

    #[test]
    fn index_parses_and_ignores_unknown_fields() {
        let json = br#"{"version":1,"future":true,"models":[
          {"id":"mirage","name":"Mirage 1","role":"reader","version":"1.0.0","url":"downloads/models/mirage-1.0.0.hushmodel",
           "sha256":"4249a0f7515272ff76b9414bec17d7e7daf84b15b66c7fb4f17fce1e66f9f237","size":22000000,"description":"Reads text","recall":0.97,"median_ms":900,"extra":1},
          {"id":"big","name":"Big","role":"checker","version":"2","url":"https://x.test/b.hushmodel","sha256":"4249a0f7515272ff76b9414bec17d7e7daf84b15b66c7fb4f17fce1e66f9f237","size":5,"engine":"cactus-text-v9"}]}"#;
        let ix = parse_index(json).unwrap();
        assert_eq!(ix.models.len(), 2);
        assert_eq!(ix.models[0].recall, Some(0.97));
        assert_eq!(ix.models[0].false_blurs, None);
        assert!(ix.models[0].usable() && !ix.models[1].usable());
        assert_eq!(ix.models[0].size_label(), "22 MB");
        assert_eq!(resolve_url("https://h.test/", &ix.models[0].url), "https://h.test/downloads/models/mirage-1.0.0.hushmodel");
        assert_eq!(resolve_url("https://h.test", &ix.models[1].url), "https://x.test/b.hushmodel");
        assert!(parse_index(b"{nope").is_err());
        assert!(parse_index(br#"{"models":[{"id":"x"}]}"#).is_err());
        assert_eq!(parse_index(b"{}").unwrap().models.len(), 0);
    }
}
