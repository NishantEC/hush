//! Personal-name detection with Apple's NaturalLanguage framework (`NLTagger`, name-type
//! scheme, tag `PersonalName`). Runs on the device; no network.
use crate::pii::NameFinder;
use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::AnyThread;
use objc2_foundation::{NSRange, NSString};
use objc2_natural_language::{NLTag, NLTagPersonalName, NLTagSchemeNameType, NLTagger, NLTaggerOptions, NLTokenUnit};
use std::cell::RefCell;
use std::ops::Range;
use std::ptr::NonNull;

pub struct NlNames;

/// UTF-16 offset → byte offset in `s` (clamped to the end).
fn byte_offset(s: &str, utf16: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= utf16 {
            return i;
        }
        n += c.len_utf16();
    }
    s.len()
}

/// Byte ranges of personal names in `text`.
pub fn person_names(text: &str) -> Vec<Range<usize>> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let found: RefCell<Vec<Range<usize>>> = RefCell::new(Vec::new());
    autoreleasepool(|_| unsafe {
        let Some(scheme) = NLTagSchemeNameType else { return };
        let Some(person) = NLTagPersonalName else { return };
        let schemes = objc2_foundation::NSArray::from_slice(&[scheme]);
        let tagger = NLTagger::initWithTagSchemes(NLTagger::alloc(), &schemes);
        let s = NSString::from_str(text);
        tagger.setString(Some(&s));
        let len = text.encode_utf16().count();
        let block = RcBlock::new(|tag: *mut NLTag, range: NSRange, _stop: NonNull<objc2::runtime::Bool>| {
            // SAFETY: a non-null tag is a live NLTag for the duration of the callback.
            let is_person = !tag.is_null() && (*tag).isEqualToString(person);
            if is_person {
                let (a, b) = (byte_offset(text, range.location), byte_offset(text, range.location + range.length));
                found.borrow_mut().push(a..b);
            }
        });
        let opts = NLTaggerOptions::OmitWhitespace | NLTaggerOptions::OmitPunctuation | NLTaggerOptions::OmitOther | NLTaggerOptions::JoinNames;
        tagger.enumerateTagsInRange_unit_scheme_options_usingBlock(NSRange::new(0, len), NLTokenUnit::Word, scheme, opts, &block);
    });
    found.into_inner()
}

impl NameFinder for NlNames {
    fn names(&self, text: &str) -> Vec<Range<usize>> {
        person_names(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(s: &str) -> Vec<&str> {
        person_names(s).into_iter().map(|r| &s[r]).collect()
    }

    #[test]
    fn finds_full_names() {
        assert!(found("Meeting with Priya Nair about the invoice").iter().any(|n| n.contains("Priya")));
        assert!(found("Dr. Smith's patient Maria Garcia").iter().any(|n| n.contains("Maria Garcia")));
    }

    #[test]
    fn byte_ranges_survive_non_ascii() {
        let s = "Café meeting with Priya Nair";
        let r = person_names(s);
        assert!(r.iter().any(|r| s[r.clone()].contains("Priya")), "{r:?}");
    }

    /// Sample lines that are not names. NLTagger is a model, so this documents behaviour
    /// rather than guaranteeing it; these are the lines the app is most likely to meet.
    #[test]
    fn ordinary_lines_are_not_names() {
        for s in ["Invoice 2291 is overdue", "Project Blue Heron", "Jordan", "Call me on +91 98765 43210",
                  "Quarterly roadmap review notes", "Paneer Tikka Sandwich", "Settings  Privacy  Security"] {
            assert!(found(s).is_empty(), "{s:?} -> {:?}", found(s));
        }
    }

    #[test]
    fn names_flow_through_scan_when_on() {
        use crate::pii::{scan, Kind, Kinds};
        let line = "Meeting with Priya Nair about the invoice";
        let off = Kinds { name: false, ..Kinds::default() };
        assert!(scan(line, &off, Some(&NlNames)).is_empty());
        let hits = scan(line, &Kinds::default(), Some(&NlNames));
        assert!(hits.iter().all(|h| h.kind == Kind::Name) && !hits.is_empty());
    }
}
