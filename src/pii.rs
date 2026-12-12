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
}

fn d() -> &'static Detectors {
    static D: OnceLock<Detectors> = OnceLock::new();
    D.get_or_init(|| Detectors {
        // normal address, or an address in angle brackets whose "@" OCR dropped: "<accountsacme-payroll.co>"
        // also "name@domain io" (OCR dropped the dot) and "<namedomain.co>" (OCR dropped the @)
        email: Regex::new(r"[\w.+-]{2,}@\s?[\w-]{2,}|[\w.+-]{2,}\s@\s?[\w-]{2,}\.[a-zA-Z]{2,}|<[\w.+-]{2,}[\w-]*\.[a-zA-Z]{2,}>").unwrap(),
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

/// Byte ranges of the private values in one OCR line: the digits of "Card: 4111 …", the value of
/// "password: …", the address in "From: …". Labels around them stay visible. A range covering the
/// whole line means "hide all of it" (a label whose value OCR put somewhere else).
/// Empty when `detect` finds nothing.
pub fn spans(line: &str) -> Vec<Range<usize>> {
    let d = d();
    let end = line.trim_end().len();
    let mut out: Vec<Range<usize>> = Vec::new();
    // from `from` to the end of the line, skipping spaces and quotes; whole line if nothing is left
    let value_after = |from: usize| -> Range<usize> {
        let rest = line[from..].trim_start_matches(|c: char| c.is_whitespace() || "\"'".contains(c));
        let start = line.len() - rest.len();
        if start < end { start..end } else { 0..end }
    };
    let folded = fold(line);
    for m in d.label.find_iter(&folded).chain(d.secret.find_iter(line)) {
        if m.as_str().ends_with([':', '=', '-']) {
            out.push(value_after(m.end()));
        } else {
            // "email j.carter…": the value starts after the label word
            let sp = line[m.start()..].find(char::is_whitespace).map_or(m.end(), |i| m.start() + i);
            out.push(value_after(sp));
        }
    }
    for m in d.env.find_iter(line) {
        let sep = m.as_str().find(['=', ':', '-']).map_or(0, |i| i + 1);
        let v = line[m.start() + sep..m.end()].trim_start();
        out.push(m.end() - v.len()..m.end());
    }
    out.extend(d.db_cli.find_iter(line).map(|m| m.range()));
    let digits = digitize(line);
    let line_d = digits.as_str();
    // the detector stops at the domain's first label; the value runs to the end of the address
    out.extend(d.email.find_iter(line_d).map(|m| {
        let tail = line_d[m.end()..].find(|c: char| !(c.is_alphanumeric() || "._-".contains(c))).unwrap_or(line_d.len() - m.end());
        m.start()..(m.end() + tail)
    }));
    let keys: Vec<Range<usize>> = d.apikey.find_iter(line_d).map(|m| m.range()).collect();
    if keys.is_empty() {
        out.extend(d.token.find_iter(line_d).filter(|m| is_mixed_token(m.as_str())).map(|m| m.range()));
        out.extend(d.caps_token.find_iter(line_d)
            .filter(|m| m.as_str().chars().any(|c| c.is_ascii_digit()) && m.as_str().chars().any(|c| c.is_ascii_alphabetic()))
            .map(|m| m.range()));
    }
    out.extend(keys);
    for re in [&d.pan, &d.aadhaar, &d.ssn] {
        out.extend(re.find_iter(line_d).map(|m| m.range()));
    }
    let no_dates = blank_dates(line_d);
    for m in d.digit_run.find_iter(&no_dates) {
        let n = m.as_str().chars().filter(|c| c.is_ascii_digit()).count();
        if n >= 13 || (10..=12).contains(&n) || (n >= 7 && m.as_str().starts_with(['+', '('])) {
            out.push(m.range());
        }
    }
    merge(out)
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

/// Kinds of private info found in one OCR line. Empty = nothing found.
pub fn detect(line: &str) -> Vec<&'static str> {
    let d = d();
    let mut kinds = Vec::new();
    if d.label.is_match(&crate::rules::normalize(line)) || d.env.is_match(line) || d.db_cli.is_match(line) {
        kinds.push("labelled");
    }
    let digits = digitize(line);
    let line = digits.as_str();
    if d.email.is_match(line) {
        kinds.push("email");
    }
    if d.apikey.is_match(line) {
        kinds.push("apikey");
    } else if d.token.find_iter(line).any(|m| is_mixed_token(m.as_str()))
        || d.caps_token.find_iter(line).any(|m| m.as_str().chars().any(|c| c.is_ascii_digit()) && m.as_str().chars().any(|c| c.is_ascii_alphabetic())) {
        kinds.push("token");
    }
    if d.secret.is_match(line) {
        kinds.push("secret");
    }
    if d.pan.is_match(line) {
        kinds.push("pan");
    }
    if d.aadhaar.is_match(line) {
        kinds.push("aadhaar");
    }
    if d.ssn.is_match(line) {
        kinds.push("ssn");
    }
    // Long digit runs: drop dates first so "2026-12-08 10" never looks like a phone.
    let no_dates = blank_dates(line);
    for m in d.digit_run.find_iter(&no_dates) {
        let n = m.as_str().chars().filter(|c| c.is_ascii_digit()).count();
        if n >= 13 {
            // includes garbled runs over 19 digits (overlapping OCR pieces repeat digits)
            // Luhn only labels it: OCR misreads digits, so a failed checksum still hides.
            let k = if luhn(m.as_str()) { "card" } else { "number" };
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        } else if ((10..=12).contains(&n) || (n >= 7 && m.as_str().starts_with(['+', '('])))
            && !kinds.contains(&"phone") && !kinds.contains(&"aadhaar") {
            kinds.push("phone");
        }
    }
    kinds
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
}
