//! Built-in private-info detectors. Lenient on purpose: OCR misreads characters,
//! and a missed secret is worse than an extra blur.
use regex::Regex;
use std::sync::OnceLock;

struct Detectors {
    email: Regex,
    digit_run: Regex,
    date: Regex,
    apikey: Regex,
    token: Regex,
    secret: Regex,
    pan: Regex,
    aadhaar: Regex,
    ssn: Regex,
}

fn d() -> &'static Detectors {
    static D: OnceLock<Detectors> = OnceLock::new();
    D.get_or_init(|| Detectors {
        email: Regex::new(r"[\w.+-]+\s?@\s?[\w-]+(\.[\w-]+)+").unwrap(),
        // digits with spaces, dots, dashes, parens between them
        digit_run: Regex::new(r"\+?\(?\d[\d\s().-]*\d").unwrap(),
        date: Regex::new(r"\b\d{4}[-/.]\d{1,2}[-/.]\d{1,2}\b|\b\d{1,2}[-/.]\d{1,2}[-/.]\d{2,4}\b").unwrap(),
        apikey: Regex::new(
            r"(?i)\b(sk|pk|rk)[-_][a-z0-9_-]{6,}|\b(ghp|gho|ghu|ghs|github_pat)_[a-z0-9_]{6,}|\bxox[abposr]-[a-z0-9-]{6,}|\bAKIA[0-9A-Z]{8,}|\bAIza[0-9A-Za-z_-]{8,}|\beyJ[a-zA-Z0-9_-]{8,}",
        )
        .unwrap(),
        token: Regex::new(r"[A-Za-z0-9_\-]{24,}").unwrap(),
        secret: Regex::new(r"(?i)(api[_ -]?key|secret|token|passw(or)?d|pwd|bearer|authorization|private[_ -]?key)\s*[:=]").unwrap(),
        pan: Regex::new(r"\b[A-Z]{5}\d{4}[A-Z]\b").unwrap(),
        aadhaar: Regex::new(r"\b\d{4}\s\d{4}\s\d{4}\b").unwrap(),
        ssn: Regex::new(r"\b\d{3}-\d{2}-\d{4}\b").unwrap(),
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

/// Kinds of private info found in one OCR line. Empty = nothing found.
pub fn detect(line: &str) -> Vec<&'static str> {
    let d = d();
    let mut kinds = Vec::new();
    if d.email.is_match(line) {
        kinds.push("email");
    }
    if d.apikey.is_match(line) {
        kinds.push("apikey");
    } else if d.token.find_iter(line).any(|m| is_mixed_token(m.as_str())) {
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
    let no_dates = d.date.replace_all(line, " ");
    for m in d.digit_run.find_iter(&no_dates) {
        let n = m.as_str().chars().filter(|c| c.is_ascii_digit()).count();
        if (13..=19).contains(&n) {
            // Luhn only labels it: OCR misreads digits, so a failed checksum still hides.
            let k = if luhn(m.as_str()) { "card" } else { "number" };
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        } else if (10..=12).contains(&n) && !kinds.contains(&"phone") && !kinds.contains(&"aadhaar") {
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
    fn mixed_case_long_token() {
        assert!(detect("Authorization header x9KfQ2mZpL7rT4vB8nW1cY6d").contains(&"token"));
    }
}
