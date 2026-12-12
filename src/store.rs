//! Persistent state: rules, hotkey, chosen display. Saved as human-readable JSON.
use crate::pii::Kinds;
use crate::rules::Rule;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Carbon virtual key code + modifier mask (cmdKey 0x100, shiftKey 0x200, optionKey 0x800, controlKey 0x1000).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hotkey {
    pub key_code: u32,
    pub modifiers: u32,
}

impl Default for Hotkey {
    fn default() -> Self {
        Hotkey { key_code: 0x0F, modifiers: 0x1000 | 0x0800 } // ⌃⌥R
    }
}

impl Hotkey {
    pub fn label(&self) -> String {
        let mut s = String::new();
        if self.modifiers & 0x1000 != 0 { s.push('⌃'); }
        if self.modifiers & 0x0800 != 0 { s.push('⌥'); }
        if self.modifiers & 0x0200 != 0 { s.push('⇧'); }
        if self.modifiers & 0x0100 != 0 { s.push('⌘'); }
        s.push_str(key_name(self.key_code));
        s
    }
}

fn key_name(code: u32) -> &'static str {
    const NAMES: [(u32, &str); 12] = [(0x0F, "R"), (0x00, "A"), (0x01, "S"), (0x02, "D"), (0x03, "F"), (0x04, "H"), (0x05, "G"),
        (0x09, "V"), (0x0B, "B"), (0x2D, "N"), (0x2E, "M"), (0x31, "Space")];
    NAMES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n).unwrap_or("?")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub enabled: bool,
    pub rules: Vec<Rule>,
    pub hotkey: Hotkey,
    /// CGDirectDisplayID of the display to redact; None = main display.
    pub display: Option<u32>,
    pub onboarded: bool,
    /// Which kinds of private info are hidden. Old files without it get the defaults.
    pub kinds: Kinds,
    /// Installed model packs and which one is active per role. Old files without it get none.
    #[serde(default)]
    pub models: Models,
    /// When on, Hush makes no network requests at all and hides its download buttons.
    #[serde(default)]
    pub never_online: bool,
}

/// A model pack that is installed on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InstalledModel {
    pub id: String,
    pub name: String,
    pub version: String,
    pub role: String,
    pub engine: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Models {
    pub installed: Vec<InstalledModel>,
    /// role ("reader", "checker") -> id of the active installed model.
    pub active: std::collections::BTreeMap<String, String>,
}

impl Default for State {
    fn default() -> Self {
        State { enabled: true, rules: Vec::new(), hotkey: Hotkey::default(), display: None, onboarded: false, kinds: Kinds::default(), models: Models::default(), never_online: false }
    }
}

/// `$VEIL_STATE` if set (used by tests), else `~/Library/Application Support/Hush/state.json`.
pub fn default_path() -> PathBuf {
    if let Some(p) = std::env::var_os("VEIL_STATE") {
        return PathBuf::from(p);
    }
    home().join("Library/Application Support/Hush/state.json")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// One-time migration from the app's previous names. Call after taking the single-instance lock.
/// Returns the path to load and save from: `new`, or the old file if copying it failed.
pub fn migrate_legacy(new: &Path) -> PathBuf {
    if std::env::var_os("VEIL_STATE").is_some() {
        return new.to_path_buf();
    }
    // the app was called Veil, then Pixie, before Hush
    for old in ["Pixie", "Veil"] {
        let old = home().join(format!("Library/Application Support/{old}/state.json"));
        if old.exists() {
            return migrate_from(&old, new);
        }
    }
    new.to_path_buf()
}

fn migrate_from(old: &Path, new: &Path) -> PathBuf {
    if new.exists() || !old.exists() {
        return new.to_path_buf();
    }
    // copy to a temp file and rename, so a half-written copy can never shadow the old rules
    let tmp = new.with_extension("json.tmp");
    let copied = new.parent().map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::copy(old, &tmp))
        .and_then(|_| std::fs::rename(&tmp, new));
    if copied.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return old.to_path_buf();
    }
    new.to_path_buf()
}

impl State {
    /// Load state; a missing file gives defaults, a corrupt one is moved to `.bak` and defaults are used.
    pub fn load(path: &Path) -> State {
        match std::fs::read_to_string(path) {
            Err(_) => State::default(),
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                eprintln!("veil: state file unreadable ({e}); starting fresh, old copy kept as .bak");
                let _ = std::fs::rename(path, path.with_extension("json.bak"));
                State::default()
            }),
        }
    }

    /// Atomic save: write a temp file next to it, then rename.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veil-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn roundtrip() {
        let p = tmpdir("rt").join("state.json");
        let mut s = State::default();
        s.rules.push(Rule::HidePhrase { text: "falcon".into() });
        s.rules.push(Rule::HideRegion { x: 1.0, y: 2.0, w: 3.0, h: 4.0 });
        s.display = Some(7);
        s.save(&p).unwrap();
        assert_eq!(State::load(&p), s);
    }

    #[test]
    fn load_corrupt_state_falls_back() {
        let d = tmpdir("bad");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("state.json");
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(State::load(&p), State::default());
        assert!(d.join("state.json.bak").exists());
        assert!(!p.exists());
    }

    #[test]
    fn missing_fields_use_defaults() {
        let d = tmpdir("partial");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("state.json");
        std::fs::write(&p, r#"{"enabled": false}"#).unwrap();
        let s = State::load(&p);
        assert!(!s.enabled);
        assert_eq!(s.hotkey, Hotkey::default());
    }

    #[test]
    fn hotkey_label() {
        assert_eq!(Hotkey::default().label(), "⌃⌥R");
    }

    #[test]
    fn migrate_neither_file() {
        let d = tmpdir("mig0");
        let new = d.join("Hush/state.json");
        assert_eq!(migrate_from(&d.join("Veil/state.json"), &new), new);
        assert!(!new.exists());
    }

    #[test]
    fn migrate_copies_old_rules() {
        let d = tmpdir("mig1");
        let (old, new) = (d.join("Veil/state.json"), d.join("Hush/state.json"));
        let mut s = State::default();
        s.rules.push(Rule::HidePhrase { text: "falcon".into() });
        s.save(&old).unwrap();
        assert_eq!(migrate_from(&old, &new), new);
        assert_eq!(State::load(&new), s);
        assert!(!new.with_extension("json.tmp").exists());
    }

    #[test]
    fn migrate_keeps_existing_new_file() {
        let d = tmpdir("mig2");
        let (old, new) = (d.join("Veil/state.json"), d.join("Hush/state.json"));
        State::default().save(&old).unwrap();
        let mut s = State::default();
        s.display = Some(3);
        s.save(&new).unwrap();
        assert_eq!(migrate_from(&old, &new), new);
        assert_eq!(State::load(&new), s);
    }

    #[test]
    fn migrate_failure_falls_back_to_old() {
        let d = tmpdir("mig3");
        let old = d.join("Veil/state.json");
        State::default().save(&old).unwrap();
        std::fs::write(d.join("Hush"), b"not a folder").unwrap();
        assert_eq!(migrate_from(&old, &d.join("Hush/state.json")), old);
    }

    #[test]
    fn old_state_without_kinds_loads_with_defaults() {
        let d = tmpdir("oldkinds");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("state.json");
        std::fs::write(&p, r#"{"enabled": true, "rules": [{"kind":"hide_phrase","text":"falcon"}], "hotkey": {"key_code": 15, "modifiers": 6144}, "display": null, "onboarded": true}"#).unwrap();
        assert!(!d.join("state.json.bak").exists());
        let s = State::load(&p);
        assert_eq!(s.rules.len(), 1);
        assert_eq!(s.kinds, Kinds::default());
        assert!(s.kinds.email && s.kinds.name);
    }

    #[test]
    fn old_state_without_models_loads() {
        let d = tmpdir("oldmodels");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("state.json");
        std::fs::write(&p, r#"{"enabled": true, "rules": [], "hotkey": {"key_code": 15, "modifiers": 6144}, "display": 3, "onboarded": true, "kinds": {"name": false}}"#).unwrap();
        let s = State::load(&p);
        assert!(!d.join("state.json.bak").exists());
        assert_eq!(s.display, Some(3));
        assert!(s.models.installed.is_empty() && s.models.active.is_empty());
        assert!(!s.never_online, "never_online defaults to off");
        assert!(!s.kinds.name);
        // and the new fields round-trip
        let mut s = s;
        s.never_online = true;
        s.models.active.insert("reader".into(), "mirage".into());
        s.save(&p).unwrap();
        assert_eq!(State::load(&p), s);
    }

    #[test]
    fn kinds_roundtrip_and_partial() {
        let p = tmpdir("kinds").join("state.json");
        let mut s = State::default();
        s.kinds.name = false;
        s.kinds.phone = false;
        s.save(&p).unwrap();
        assert_eq!(State::load(&p).kinds, s.kinds);
        // a kinds object that only mentions one field keeps defaults for the rest
        std::fs::write(&p, r#"{"kinds": {"phone": false}}"#).unwrap();
        let k = State::load(&p).kinds;
        assert!(k.name && k.email && k.card && !k.phone);
    }
}
