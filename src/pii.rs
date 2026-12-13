//! Built-in private-info detectors. Lenient on purpose: OCR misreads characters,
//! and a missed secret is worse than an extra blur.
use regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;

struct Detectors {
    email: Regex,
    digit_run: Regex,
    date: Regex,
    apikey: Regex,
    token: Regex,
    caps_token: Regex,
    secret: Regex,
    pan: Regex,
    aadhaar: Regex,
    ssn: Regex,
    label: Regex,
    env: Regex,
    db_cli: Regex,
    person_label: Regex,
}

fn d() -> &'static Detectors {
    static D: OnceLock<Detectors> = OnceLock::new();
    D.get_or_init(|| Detectors {
        // normal address, or an address in angle brackets whose "@" OCR dropped: "<accountsacme-payroll.co>"
        // also "name@domain io" (OCR dropped the dot) and "<namedomain.co>" (OCR dropped the @)
        email: Regex::new(r"[\w.+-]{2,}[@®]\s?[\w-]{2,}|[\w.+-]{2,}\s[@®]\s?[\w-]{2,}\.[a-zA-Z]{2,}|<[\w.+-]{2,}[\w-]*\.[a-zA-Z]{2,}>").unwrap(),
        // digits with spaces, dots, dashes, parens between them
        digit_run: Regex::new(r"\+?\(?\d[\d\s().-]*\d").unwrap(),
        // no leading \b: OCR glues words to dates ("passed2026-12-08")
        date: Regex::new(r"\d{4}[-/.]\d{1,2}[-/.]\d{1,2}\b|\b\d{1,2}[-/.]\d{1,2}[-/.]\d{2,4}\b").unwrap(),
        apikey: Regex::new(
            // sk-/pk-/rk- keys may be glued to the previous word by OCR ("KEYsk-live-9TA2"), so no \b, but a digit is required
            r"(?i)(sk|pk|rk)[-_](?:[a-z]+[-_])?[a-z0-9]*\d[a-z0-9_-]{4,}|\b(ghp|gho|ghu|ghs|github_pat)_[a-z0-9_]{6,}|\bxox[abposr]-[a-z0-9-]{6,}|\bAKIA[0-9A-Z]{8,}|\bAIza[0-9A-Za-z_-]{8,}|\beyJ[a-zA-Z0-9_-]{8,}",
        )
        .unwrap(),
        token: Regex::new(r"[A-Za-z0-9_\-]{20,}").unwrap(),
        caps_token: Regex::new(r"\b[A-Z0-9]{16,}\b").unwrap(),
        secret: Regex::new(r"(?i)(api[_ -]?key|secret|token|passw(or)?d|pwd|bearer|authorization|private[_ -]?key)\s*[:=]").unwrap(),
        pan: Regex::new(r"\b[A-Z]{5}\d{4}[A-Z]\b").unwrap(),
        aadhaar: Regex::new(r"\b\d{4}\s\d{4}\s\d{4}\b").unwrap(),
        ssn: Regex::new(r"\b\d{3}-\d{2}-\d{4}\b").unwrap(),
        // field labels, matched on normalize()d text (so "email" is "emall", "mobile" is "moblle")
        label: Regex::new(r#"(e-?mall|password|passwd|pwd|phone|moblle|secret|token|apl[_ ]?key|aplkey|ssn|card ?(no|number))["'\s]*[:=-]|e-?mall:?\s+[\w+-]+\.[\w+-]"#).unwrap(),
        // ENV_STYLE_NAME containing a sensitive word, then a separator and a value
        env: Regex::new(r"(?i)\b\w*_\w*(pass|secret|token|key|pwd|email|phone|ssn|card)\w*\s*[-=:]\s*\S{3,}|\b\w*(pass|secret|token|key|pwd|email|phone)\w*_\w*\s*[-=:]\s*\S{3,}").unwrap(),
        // labels whose value is a person's name or a health/identity number; `-` is not a separator here
        person_label: Regex::new(r#"(?i)\b(patient\s*name|patient|name|dob|date\s*of\s*birth|mrn|member\s*id)["']?\s*[:=]"#).unwrap(),
        db_cli: Regex::new(r"(?i)\s-u\s*\S+\s+-p\S{3,}|--password[= ]\S{3,}").unwrap(),
    })
}

/// Luhn checksum over the digits of `s`.
pub fn luhn(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() < 2 {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| if i % 2 == 1 { let y = x * 2; if y > 9 { y - 9 } else { y } } else { x })
        .sum();
    sum % 10 == 0
}

fn is_mixed_token(t: &str) -> bool {
    let up = t.chars().any(|c| c.is_ascii_uppercase());
    let lo = t.chars().any(|c| c.is_ascii_lowercase());
    let dg = t.chars().any(|c| c.is_ascii_digit());
    up && lo && dg
}

/// In tokens that are mostly digits, map OCR look-alikes back to digits ("O78-05-1120" → "078-05-1120").
pub fn digitize(line: &str) -> String {
    line.split(' ')
        .map(|tok| {
            let n = tok.chars().count().max(1);
            let digitish = tok.chars().filter(|c| c.is_ascii_digit() || "-().+/".contains(*c)).count();
            if tok.chars().any(|c| c.is_ascii_digit()) && digitish * 10 >= n * 6 {
                tok.chars().map(|c| match c { 'O' | 'o' => '0', 'I' | 'l' | '|' => '1', 'B' => '8', 'S' | 's' => '5', c => c }).collect()
            } else {
                tok.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Replace dates with spaces of the same byte length, so offsets still line up with the input.
fn blank_dates(line: &str) -> String {
    let mut out = line.to_string();
    for m in d().date.find_iter(line) {
        out.replace_range(m.range(), &" ".repeat(m.len()));
    }
    out
}

/// Lowercase and fold OCR confusions like `rules::normalize`, but keep every byte offset.
fn fold(line: &str) -> String {
    line.chars()
        .map(|c| match c.to_ascii_lowercase() {
            '0' => 'o',
            '1' | 'i' | '|' | '!' => 'l',
            '5' => 's',
            '8' => 'b',
            c => c,
        })
        .collect()
}

/// One kind of private info the user can switch on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Email,
    Card,
    Phone,
    ApiKey,
    /// Aadhaar, PAN, SSN, plus DOB / MRN / member-ID values after their labels.
    IdNumber,
    /// Values after `password:`, `secret:`, `token:` and the like.
    Secret,
    Name,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Email, Kind::Card, Kind::Phone, Kind::ApiKey, Kind::IdNumber, Kind::Secret, Kind::Name];
}

/// Which kinds are hidden. Everything is on by default. Names are the one most likely to hide an ordinary word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kinds {
    pub email: bool,
    pub card: bool,
    pub phone: bool,
    pub api_key: bool,
    pub id_number: bool,
    pub secret: bool,
    pub name: bool,
}

impl Default for Kinds {
    fn default() -> Self {
        Kinds { email: true, card: true, phone: true, api_key: true, id_number: true, secret: true, name: true }
    }
}

impl Kinds {
    pub fn get(&self, k: Kind) -> bool {
        match k {
            Kind::Email => self.email,
            Kind::Card => self.card,
            Kind::Phone => self.phone,
            Kind::ApiKey => self.api_key,
            Kind::IdNumber => self.id_number,
            Kind::Secret => self.secret,
            Kind::Name => self.name,
        }
    }
    pub fn set(&mut self, k: Kind, on: bool) {
        match k {
            Kind::Email => self.email = on,
            Kind::Card => self.card = on,
            Kind::Phone => self.phone = on,
            Kind::ApiKey => self.api_key = on,
            Kind::IdNumber => self.id_number = on,
            Kind::Secret => self.secret = on,
            Kind::Name => self.name = on,
        }
    }
}

/// Finds personal names in text. Platform-specific (Apple NaturalLanguage on macOS); the core
/// only knows this trait. Returns byte ranges into `text`.
pub trait NameFinder: Send + Sync {
    fn names(&self, text: &str) -> Vec<Range<usize>>;
}

static NAMES: OnceLock<Box<dyn NameFinder>> = OnceLock::new();

/// Register the platform's name finder once at startup. Without one, only `Name:`-style labels hide names.
pub fn set_name_finder(f: Box<dyn NameFinder>) {
    let _ = NAMES.set(f);
}

/// One private value found in a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: Kind,
    /// Short reason, shown in logs and `Verdict::why`.
    pub label: &'static str,
    pub range: Range<usize>,
}

/// Which kind a label word belongs to, from its folded (OCR-normalized) text.
fn label_kind(folded: &str) -> Kind {
    if folded.contains("mall") {
        Kind::Email
    } else if folded.contains("phone") || folded.contains("moblle") {
        Kind::Phone
    } else if folded.contains("apl") {
        Kind::ApiKey
    } else if folded.contains("ssn") {
        Kind::IdNumber
    } else if folded.contains("card") {
        Kind::Card
    } else {
        Kind::Secret
    }
}

/// Which kind an ENV_STYLE_NAME belongs to.
fn env_kind(name: &str) -> Kind {
    let n = name.to_ascii_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["pass", "secret", "token", "pwd"]) {
        Kind::Secret
    } else if has(&["email"]) {
        Kind::Email
    } else if has(&["phone"]) {
        Kind::Phone
    } else if has(&["ssn"]) {
        Kind::IdNumber
    } else if has(&["card"]) {
        Kind::Card
    } else {
        Kind::ApiKey
    }
}

/// Every private value in one OCR line, tagged with its kind. Kinds that are switched off are
/// not returned. `names` is used only when names are switched on.
pub fn scan(line: &str, kinds: &Kinds, names: Option<&dyn NameFinder>) -> Vec<Hit> {
    let d = d();
    let end = line.trim_end().len();
    let mut out: Vec<Hit> = Vec::new();
    // from `from` to the end of the line, skipping spaces and quotes; whole line if nothing is left
    let value_after = |from: usize| -> Range<usize> {
        let rest = line[from..].trim_start_matches(|c: char| c.is_whitespace() || "\"'".contains(c));
        let start = line.len() - rest.len();
        if start < end { start..end } else { 0..end }
    };
    // "Name: value" → the value; "email j.carter…" → the value after the label word
    let label_value = |m: &regex::Match| -> Range<usize> {
        if m.as_str().ends_with([':', '=', '-']) {
            value_after(m.end())
        } else {
            let sp = line[m.start()..].find(char::is_whitespace).map_or(m.end(), |i| m.start() + i);
            value_after(sp)
        }
    };
    let folded = fold(line);
    for m in d.label.find_iter(&folded) {
        out.push(Hit { kind: label_kind(m.as_str()), label: "labelled", range: label_value(&m) });
    }
    for m in d.secret.find_iter(line) {
        let kind = if m.as_str().to_ascii_lowercase().contains("key") { Kind::ApiKey } else { Kind::Secret };
        out.push(Hit { kind, label: "secret", range: label_value(&m) });
    }
    if kinds.name || kinds.id_number {
        for m in d.person_label.find_iter(line) {
            let w = m.as_str().to_ascii_lowercase();
            let kind = if w.starts_with("name") || w.starts_with("patient") { Kind::Name } else { Kind::IdNumber };
            out.push(Hit { kind, label: "labelled", range: label_value(&m) });
        }
    }
    for m in d.env.find_iter(line) {
        let sep = m.as_str().find(['=', ':', '-']).map_or(0, |i| i + 1);
        let v = line[m.start() + sep..m.end()].trim_start();
        let kind = env_kind(&m.as_str()[..sep]);
        out.push(Hit { kind, label: "labelled", range: m.end() - v.len()..m.end() });
    }
    out.extend(d.db_cli.find_iter(line).map(|m| Hit { kind: Kind::Secret, label: "labelled", range: m.range() }));
    let digits = digitize(line);
    let line_d = digits.as_str();
    // the detector stops at the domain's first label; the value runs to the end of the address
    out.extend(d.email.find_iter(line_d).map(|m| {
        let tail = line_d[m.end()..].find(|c: char| !(c.is_alphanumeric() || "._-".contains(c))).unwrap_or(line_d.len() - m.end());
        Hit { kind: Kind::Email, label: "email", range: m.start()..(m.end() + tail) }
    }));
    let keys: Vec<Range<usize>> = d.apikey.find_iter(line_d).map(|m| m.range()).collect();
    if keys.is_empty() {
        let tok = |range: Range<usize>| Hit { kind: Kind::ApiKey, label: "token", range };
        out.extend(d.token.find_iter(line_d).filter(|m| is_mixed_token(m.as_str())).map(|m| tok(m.range())));
        out.extend(d.caps_token.find_iter(line_d)
            .filter(|m| m.as_str().chars().any(|c| c.is_ascii_digit()) && m.as_str().chars().any(|c| c.is_ascii_alphabetic()))
            .map(|m| tok(m.range())));
    }
    out.extend(keys.into_iter().map(|range| Hit { kind: Kind::ApiKey, label: "apikey", range }));
    let mut ids = Vec::new();
    for (re, label) in [(&d.pan, "pan"), (&d.aadhaar, "aadhaar"), (&d.ssn, "ssn")] {
        ids.extend(re.find_iter(line_d)
            // "1234 5678 9012" inside a longer spaced number (a card) is not an Aadhaar number
            .filter(|m| label != "aadhaar" || !(joined_to_digits(line_d, m.start(), m.end())))
            .map(|m| Hit { kind: Kind::IdNumber, label, range: m.range() }));
    }
    // a PAN whose letters/digits OCR swapped (O/0, I/1, S/5, B/8): the regex above needs them exact
    let mut at = 0;
    for tok in line_d.split(' ') {
        let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if pan_lookalike(t) {
            let start = at + tok.find(t).unwrap_or(0);
            if !ids.iter().any(|h: &Hit| h.range.start < start + t.len() && start < h.range.end) {
                ids.push(Hit { kind: Kind::IdNumber, label: "pan", range: start..start + t.len() });
            }
        }
        at += tok.len() + 1;
    }
    let id_ranges: Vec<Range<usize>> = ids.iter().map(|h| h.range.clone()).collect();
    out.extend(ids);
    let no_dates = blank_dates(line_d);
    for m in d.digit_run.find_iter(&no_dates) {
        // a 12-digit run that is an Aadhaar number belongs to the ID kind, not to phone numbers
        if id_ranges.iter().any(|r| r.start <= m.start() && m.end() <= r.end) {
            continue;
        }
        let n = m.as_str().chars().filter(|c| c.is_ascii_digit()).count();
        if n >= 13 {
            // Luhn only labels it: OCR misreads digits, so a failed checksum still hides.
            let label = if luhn(m.as_str()) { "card" } else { "number" };
            out.push(Hit { kind: Kind::Card, label, range: m.range() });
        } else if (10..=12).contains(&n) || (n >= 7 && m.as_str().starts_with(['+', '('])) {
            out.push(Hit { kind: Kind::Phone, label: "phone", range: m.range() });
        }
    }
    if kinds.name {
        if let Some(f) = names {
            out.extend(f.names(line).into_iter().map(|range| Hit { kind: Kind::Name, label: "name", range }));
        }
    }
    out.retain(|h| kinds.get(h.kind));
    out
}

/// A 10-character token that becomes a PAN (5 letters, 4 digits, 1 letter) after putting back at most two
/// look-alike characters by position. Words never get there: a word would need two real digits.
pub fn pan_lookalike(tok: &str) -> bool {
    let c: Vec<char> = tok.chars().collect();
    if c.len() != 10 || !c.iter().all(|x| x.is_ascii_alphanumeric()) {
        return false;
    }
    let letter = |ch: char| match ch { '0' => 'O', '1' => 'I', '5' => 'S', '8' => 'B', '2' => 'Z', c => c };
    let digit = |ch: char| match ch { 'O' | 'D' | 'Q' => '0', 'I' => '1', 'S' => '5', 'B' => '8', 'Z' => '2', c => c };
    let mut changes = 0;
    for (i, &ch) in c.iter().enumerate() {
        let want_digit = (5..9).contains(&i);
        let f = if want_digit { digit(ch) } else { letter(ch) };
        changes += (f != ch) as u32;
        if !(if want_digit { f.is_ascii_digit() } else { f.is_ascii_uppercase() }) {
            return false;
        }
    }
    (1..=2).contains(&changes)
}

/// Is the match at `start..end` glued to more digits by a single space on either side?
fn joined_to_digits(s: &str, start: usize, end: usize) -> bool {
    let before = s[..start].strip_suffix(' ').and_then(|h| h.chars().last());
    let after = s[end..].strip_prefix(' ').and_then(|t| t.chars().next());
    before.is_some_and(|c| c.is_ascii_digit()) || after.is_some_and(|c| c.is_ascii_digit())
}

fn scan_global(line: &str, kinds: &Kinds) -> Vec<Hit> {
    scan(line, kinds, NAMES.get().map(|b| &**b))
}

/// Byte ranges of the private values in one OCR line: the digits of "Card: 4111 …", the value of
/// "password: …", the address in "From: …". Labels around them stay visible. A range covering the
/// whole line means "hide all of it" (a label whose value OCR put somewhere else).
/// Empty when `detect_with` finds nothing.
pub fn spans_with(line: &str, kinds: &Kinds) -> Vec<Range<usize>> {
    merge(scan_global(line, kinds).into_iter().map(|h| h.range).collect())
}

/// Kinds of private info found in one OCR line. Empty = nothing found.
pub fn detect_with(line: &str, kinds: &Kinds) -> Vec<&'static str> {
    let mut labels: Vec<&'static str> = Vec::new();
    for h in scan_global(line, kinds) {
        if !labels.contains(&h.label) {
            labels.push(h.label);
        }
    }
    labels
}

/// `spans_with` using the default switches (all kinds on).
pub fn spans(line: &str) -> Vec<Range<usize>> {
    spans_with(line, &Kinds::default())
}

/// `detect_with` using the default switches (all kinds on).
pub fn detect(line: &str) -> Vec<&'static str> {
    detect_with(line, &Kinds::default())
}

fn merge(mut v: Vec<Range<usize>>) -> Vec<Range<usize>> {
    v.retain(|r| r.start < r.end);
    v.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(l) if r.start <= l.end => l.end = l.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luhn_valid_and_invalid() {
        assert!(luhn("4111 1111 1111 1111"));
        assert!(!luhn("4111 1111 1111 1234"));
    }

    #[test]
    fn detects_spike_ocr_variants() {
        assert!(detect("Contact: rahul.sharma@acmecorp.com").contains(&"email"));
        assert!(detect("Contact: priya.nair@finlytics io").contains(&"email"));
        assert!(detect("ping @priya about it").is_empty());
        assert!(detect("From: HR Team account <accounts @acme-payroll.co>").contains(&"email"));
        assert!(detect("OPENALAPLKEY-sk-proj-8Ik2mQ9xLr4TZ").contains(&"apikey"));
        assert!(detect("Call me on +91 98765 43210").contains(&"phone"));
        assert!(detect("Card 4111 1111 1111 1111").contains(&"card"));
        // OCR-mangled card: checksum fails, still hidden
        assert!(detect("Card 41111111 1111 1234 oxp 09/28").contains(&"number"));
        assert!(detect("PAN: ABCPS1234K").contains(&"pan"));
        assert!(detect("Aadhaar 1234 5678 9012").contains(&"aadhaar"));
        assert!(detect("password = hunter2").contains(&"secret"));
        // OCR swapped look-alikes inside a PAN / read the @ as a registered-trademark sign
        assert!(detect("Her PAN ERALP96130 is on file").contains(&"pan"));
        assert!(detect("PAN: SKDTG8700O").contains(&"pan"));
        assert!(detect("Mail imranw®tata-steel.in today").contains(&"email"));
        assert!(!pan_lookalike("1234567890") && !pan_lookalike("ADMINISTRA") && !pan_lookalike("ABCDE1234F"));
        assert!(detect("ghp_abcdEFGH1234ijkl").contains(&"apikey"));
    }

    #[test]
    fn plain_text_is_clean() {
        for s in ["Quarterly roadmap review notes", "Place the order", "Total to pay 439", "Paneer Tikka Sandwich", "06 Dec 2026, 0923 PM",
                  "Updated 2026-12-08 10:23:45", "Tue 8 Dec 3:24PM", "a3f9c1e2b4d5a6f7e8d9c0b1a2f3e4d5c6b7a8f9"] {
            assert!(detect(s).is_empty(), "{s:?} -> {:?}", detect(s));
        }
    }

    #[test]
    fn ocr_mangled_labels_and_digits() {
        assert!(!detect("DB_PASsWORD-hunter2!x").is_empty());
        assert!(!detect("SUPPORT_EMAIL-j.carteranorthwind-maiL.com").is_empty());
        assert!(!detect(r#"('name":"Priya Nair","emai1":"priya.nairef inLytics.10""#).is_empty());
        assert!(!detect("/acmeSmysqL -u root -pSup3rs3cret!").is_empty());
        assert!(detect("sSN O78-05-1120").contains(&"ssn"));
        assert!(detect("call payroll at (415) 555-013").contains(&"phone"));
        assert!(detect("Build #4821 passed2026-12-08 14:03:22").is_empty());
        assert!(detect("Use the reset link in Settings").is_empty());
        assert!(detect("MAX_RETRIES=5").is_empty());
        assert!(detect("From: HR Team <accountsacme-payroll.co>").contains(&"email"));
        assert!(!detect("Test card for QA: 42424242 4242 424 2 42424242, any CVC.").is_empty());
        assert!(!detect("staging login (tok 9KIQ2mZpL7rT4vB8nW1cY6d) is rotated").is_empty());
        assert!(!detect("5 AWS ACCESS KEY AWs S KEY ID-AKIA KIAIOSFODNN7EXAMPLE").is_empty());
        assert!(!detect("3 OPENAI API KEYsk-live-9TA2 ive-9fA2k07xLm3Tz8Wg").is_empty());
        assert!(detect("call +1 212 555").contains(&"phone"));
        assert!(!detect("For VPN problems, email j.carter").is_empty());
        assert!(detect("work-in-progress and task-runner config").is_empty());
        assert!(detect("ThisIsTheWayWeDoIt and SPRINTRETRONOTES").is_empty());
    }

    fn shown(line: &str) -> String {
        // the line with every private span replaced by '#'
        let mut s = line.to_string();
        for r in spans(line) {
            s.replace_range(r.clone(), &"#".repeat(r.len()));
        }
        s
    }

    #[test]
    fn spans_cover_only_the_value() {
        assert_eq!(shown("Card on file: 4111 1111 1111 1111"), "Card on file: ###################");
        assert_eq!(shown("Contact: rahul.sharma@acmecorp.com today"), "Contact: ######################### today");
        assert_eq!(shown("Call me on +91 98765 43210 after 5"), "Call me on ############### after 5");
        assert_eq!(shown("password = hunter2"), "password = #######");
        assert_eq!(shown("DB_PASSWORD=tq7-Harbor-91"), "DB_PASSWORD=#############");
        assert_eq!(shown("and the key: sk-proj-8Ik2mQ9xLr4TZw"), "and the key: ######################");
        assert_eq!(shown("Card 4111 1111 1111 1111, any expiry"), "Card ###################, any expiry");
        assert_eq!(shown("Paid on 2026-12-08, card 4111 1111 1111 1111"), "Paid on 2026-12-08, card ###################");
        // a label whose value OCR read as a separate piece: hide the whole line
        assert_eq!(shown("Password:"), "#########");
    }

    #[test]
    fn spans_agree_with_detect() {
        for s in ["Contact: priya.nair@finlytics io", "From: HR Team account <accounts @acme-payroll.co>", "OPENALAPLKEY-sk-proj-8Ik2mQ9xLr4TZ",
                  "Card 41111111 1111 1234 oxp 09/28", "PAN: ABCPS1234K", "Aadhaar 1234 5678 9012", "ghp_abcdEFGH1234ijkl",
                  "DB_PASsWORD-hunter2!x", "SUPPORT_EMAIL-j.carteranorthwind-maiL.com", r#"('name":"Priya Nair","emai1":"priya.nairef inLytics.10""#,
                  "/acmeSmysqL -u root -pSup3rs3cret!", "sSN O78-05-1120", "call payroll at (415) 555-013", "From: HR Team <accountsacme-payroll.co>",
                  "Test card for QA: 42424242 4242 424 2 42424242, any CVC.", "staging login (tok 9KIQ2mZpL7rT4vB8nW1cY6d) is rotated",
                  "5 AWS ACCESS KEY AWs S KEY ID-AKIA KIAIOSFODNN7EXAMPLE", "3 OPENAI API KEYsk-live-9TA2 ive-9fA2k07xLm3Tz8Wg", "call +1 212 555",
                  "For VPN problems, email j.carter", "Authorization header x9KfQ2mZpL7rT4vB8nW1cY6d",
                  "Quarterly roadmap review notes", "Updated 2026-12-08 10:23:45", "MAX_RETRIES=5", "Build #4821 passed2026-12-08 14:03:22"] {
            assert_eq!(detect(s).is_empty(), spans(s).is_empty(), "{s:?}: detect {:?} spans {:?}", detect(s), spans(s));
        }
    }

    #[test]
    fn mixed_case_long_token() {
        assert!(detect("Authorization header x9KfQ2mZpL7rT4vB8nW1cY6d").contains(&"token"));
    }

    fn off(k: Kind) -> Kinds {
        let mut ks = Kinds::default();
        ks.set(k, false);
        ks
    }

    struct Fake;
    impl NameFinder for Fake {
        fn names(&self, text: &str) -> Vec<Range<usize>> {
            text.find("Priya Nair").map(|i| i..i + 10).into_iter().collect()
        }
    }

    #[test]
    fn each_kind_can_be_disabled() {
        let cases = [
            (Kind::Email, "Contact: rahul.sharma@acmecorp.com"),
            (Kind::Card, "Card 4111 1111 1111 1111"),
            (Kind::Phone, "Call me on +91 98765 43210"),
            (Kind::ApiKey, "ghp_abcdEFGH1234ijkl"),
            (Kind::IdNumber, "PAN: ABCPS1234K"),
            (Kind::IdNumber, "Aadhaar 1234 5678 9012"),
            (Kind::IdNumber, "sSN O78-05-1120"),
            (Kind::Secret, "password = hunter2"),
        ];
        for (k, line) in cases {
            assert!(!detect_with(line, &Kinds::default()).is_empty(), "{line:?} hidden by default");
            assert!(detect_with(line, &off(k)).is_empty(), "{line:?} with {k:?} off -> {:?}", detect_with(line, &off(k)));
            assert!(spans_with(line, &off(k)).is_empty(), "{line:?} spans with {k:?} off");
        }
        // the other kinds keep working
        assert!(!detect_with("Contact: a.b@acme.com", &off(Kind::Phone)).is_empty());
        // switching everything off hides nothing
        let none = Kinds { email: false, card: false, phone: false, api_key: false, id_number: false, secret: false, name: false };
        for (_, line) in cases {
            assert!(spans_with(line, &none).is_empty(), "{line:?}");
        }
    }

    #[test]
    fn labelled_values_follow_their_kind() {
        assert!(detect_with("email: j.carter@acme.com", &off(Kind::Email)).is_empty());
        assert!(detect_with("DB_PASSWORD=tq7-Harbor-91", &off(Kind::Secret)).is_empty());
        assert!(!detect_with("DB_PASSWORD=tq7-Harbor-91", &off(Kind::ApiKey)).is_empty());
        assert!(detect_with("phone: 98765", &off(Kind::Phone)).is_empty());
    }

    #[test]
    fn names_are_on_by_default_and_can_be_turned_off() {
        assert!(Kinds::default().name);
        assert!(Kinds::default().email && Kinds::default().secret);
        let line = "Meeting with Priya Nair today";
        assert!(scan(line, &off(Kind::Name), Some(&Fake)).is_empty());
        let hits = scan(line, &Kinds::default(), Some(&Fake));
        assert_eq!(hits.len(), 1);
        assert_eq!(&line[hits[0].range.clone()], "Priya Nair");
        // no finder registered: nothing to find
        assert!(scan(line, &Kinds::default(), None).is_empty());
    }

    fn masked(line: &str, kinds: &Kinds) -> String {
        let mut s = line.to_string();
        for r in spans_with(line, kinds) {
            s.replace_range(r.clone(), &"#".repeat(r.len()));
        }
        s
    }

    #[test]
    fn name_and_health_labels() {
        let on = Kinds::default();
        assert_eq!(masked("Name: Priya Nair", &on), "Name: ##########");
        assert_eq!(masked("Patient: Priya Nair", &on), "Patient: ##########");
        assert_eq!(masked("Patient name: Priya Nair", &on), "Patient name: ##########");
        assert_eq!(masked("DOB: 04/05/1990", &on), "DOB: ##########");
        assert_eq!(masked("Date of birth: 1990-05-04", &on), "Date of birth: ##########");
        assert_eq!(masked("MRN: 00482913", &on), "MRN: ########");
        assert_eq!(masked("Member ID: XJ-88231", &on), "Member ID: ########");
        assert_eq!(masked("\"name\": \"Priya Nair\"", &on), "\"name\": \"###########");
        // a label alone hides the whole line, like "Password:"
        assert_eq!(masked("Name:", &on), "#####");
        // names off: Name:/Patient: stay visible, but DOB/MRN/Member ID follow the ID kind
        assert_eq!(masked("Name: Priya Nair", &off(Kind::Name)), "Name: Priya Nair");
        assert_eq!(masked("MRN: 00482913", &off(Kind::Name)), "MRN: ########");
        assert_eq!(masked("MRN: 00482913", &off(Kind::IdNumber)), "MRN: 00482913");
        assert_eq!(masked("DOB: 04/05/1990", &off(Kind::IdNumber)), "DOB: 04/05/1990");
        // ordinary words that merely contain "name" are untouched
        assert_eq!(masked("Username: priya", &on), "Username: priya");
        assert_eq!(masked("Rename the file", &on), "Rename the file");
    }
}
