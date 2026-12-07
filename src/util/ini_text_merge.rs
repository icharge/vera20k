//! YURINET: merges a YuriNET server mod's INI into the game's copy of the same
//! file, key by key, as text (vera20k docs/server-mod.md). A server mod ships
//! only what it adds or changes (`rulesmd.ini` with a few `[Animations]`
//! entries and `DestroyAnim=` keys, say), and the result reads as if the
//! whole file had shipped:
//!
//! * a key the file already has, in a section it already has, takes the
//!   server mod's value (every occurrence of it in that section, so whichever
//!   one a reader takes);
//! * a key the section lacks is added at the end of the section (the first
//!   section of that name, the one lookups use);
//! * a section the file lacks is added at its end, with its keys.
//!
//! Section and key names compare without regard to case, as the game's INI
//! reader does. Everything else in the base file (comments, order, spacing,
//! line ends) stays as it was. Bytes are kept as they are: INI files are
//! single-byte text.

/// One `key=value` of the server mod's file, in order.
struct DeltaKey {
    key: Vec<u8>,
    line: Vec<u8>,
    done: bool,
}

struct DeltaSection {
    name: Vec<u8>,
    keys: Vec<DeltaKey>,
    seen: bool,
}

fn trim(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|b| !b.is_ascii_whitespace()).map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// The text of a line before a `;` comment.
fn code(line: &[u8]) -> &[u8] {
    let end = line.iter().position(|b| *b == b';').unwrap_or(line.len());
    &line[..end]
}

/// `[name]` on a line: the section's name.
fn header(line: &[u8]) -> Option<&[u8]> {
    let text = trim(code(line));
    (text.len() >= 2 && text[0] == b'[' && text[text.len() - 1] == b']')
        .then(|| trim(&text[1..text.len() - 1]))
}

/// `key=value` on a line: the key.
fn key_of(line: &[u8]) -> Option<&[u8]> {
    let text = code(line);
    let eq = text.iter().position(|b| *b == b'=')?;
    let key = trim(&text[..eq]);
    (!key.is_empty()).then_some(key)
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn parse_delta(delta: &[u8]) -> Vec<DeltaSection> {
    let mut sections: Vec<DeltaSection> = Vec::new();
    let mut current: Option<usize> = None;
    // A text editor's UTF-8 mark would hide the first section's name.
    let delta = delta.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(delta);
    for raw in delta.split(|b| *b == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(name) = header(line) {
            current = Some(match sections.iter().position(|s| same(&s.name, name)) {
                Some(index) => index,
                None => {
                    sections.push(DeltaSection { name: name.to_vec(), keys: Vec::new(), seen: false });
                    sections.len() - 1
                }
            });
            continue;
        }
        let (Some(index), Some(key)) = (current, key_of(line)) else {
            continue;
        };
        let section = &mut sections[index];
        // The whole line, a comment after the value too: INI readers drop it,
        // and in a text file (`strings.ini`) a `;` after the text is part of
        // it (`i18n`).
        let entry = DeltaKey { key: key.to_vec(), line: trim(line).to_vec(), done: false };
        // A later line for the same key wins, as the base's merge would.
        match section.keys.iter_mut().find(|k| same(&k.key, key)) {
            Some(existing) => *existing = entry,
            None => section.keys.push(entry),
        }
    }
    sections
}

/// `base` with `delta` merged into it key by key.
pub fn merge(base: &[u8], delta: &[u8]) -> Vec<u8> {
    let mut sections = parse_delta(delta);
    let newline: &[u8] = if base.windows(2).any(|w| w == b"\r\n") { b"\r\n" } else { b"\n" };
    let mut out: Vec<u8> = Vec::with_capacity(base.len() + delta.len());
    // The delta section matching the base section being copied, while it is
    // the first base section of that name.
    let mut current: Option<usize> = None;
    let flush = |out: &mut Vec<u8>, section: &mut DeltaSection| {
        for key in section.keys.iter_mut().filter(|k| !k.done) {
            out.extend_from_slice(&key.line);
            out.extend_from_slice(newline);
            key.done = true;
        }
    };
    let lines: Vec<&[u8]> = base.split(|b| *b == b'\n').collect();
    let ends_with_newline = base.last() == Some(&b'\n');
    for (number, raw) in lines.iter().enumerate() {
        let last = number + 1 == lines.len();
        if last && raw.is_empty() {
            break;
        }
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(name) = header(line) {
            if let Some(index) = current.take() {
                // Keys the section lacked go at its end, before the next header.
                flush(&mut out, &mut sections[index]);
            }
            current = sections
                .iter()
                .position(|s| same(&s.name, name) && !s.seen);
            if let Some(index) = current {
                sections[index].seen = true;
            }
        } else if let (Some(index), Some(key)) = (current, key_of(line)) {
            if let Some(entry) = sections[index].keys.iter_mut().find(|k| same(&k.key, key)) {
                out.extend_from_slice(&entry.line);
                out.extend_from_slice(if raw.ends_with(b"\r") { b"\r\n" } else { b"\n" });
                // Every occurrence takes the value; the section adds it no more.
                entry.done = true;
                continue;
            }
        }
        out.extend_from_slice(raw);
        if !last || ends_with_newline {
            out.push(b'\n');
        }
    }
    if !ends_with_newline && !out.is_empty() {
        out.extend_from_slice(newline);
    }
    if let Some(index) = current {
        flush(&mut out, &mut sections[index]);
    }
    for section in sections.iter_mut().filter(|s| !s.seen) {
        out.extend_from_slice(newline);
        out.push(b'[');
        out.extend_from_slice(&section.name);
        out.push(b']');
        out.extend_from_slice(newline);
        flush(&mut out, section);
    }
    out
}

#[cfg(all(test, tests_util))]
mod tests {
    use super::merge;

    fn m(base: &str, delta: &str) -> String {
        String::from_utf8(merge(base.as_bytes(), delta.as_bytes())).unwrap()
    }

    #[test]
    fn keys_are_replaced_or_added_and_sections_are_added() {
        let base = "; rules\n[Animations]\n0=FIRE\n1=SMOKE\n\n[GAPOWR]\nStrength=750 ; hp\n[Other]\nA=1\n";
        let delta = "[animations]\n2=GAPOWRDM\n[GAPOWR]\nDestroyAnim=GAPOWRDM\nstrength=800\n[GAPOWRDM]\nImage=GAPOWRDM\n";
        assert_eq!(
            m(base, delta),
            "; rules\n[Animations]\n0=FIRE\n1=SMOKE\n\n2=GAPOWRDM\n[GAPOWR]\nstrength=800\nDestroyAnim=GAPOWRDM\n[Other]\nA=1\n\n[GAPOWRDM]\nImage=GAPOWRDM\n"
        );
    }

    #[test]
    fn line_ends_are_kept_and_only_the_first_section_of_a_name_is_changed() {
        let base = "[A]\r\nx=1\r\n[A]\r\nx=2\r\n";
        assert_eq!(m(base, "[A]\nx=9\ny=3\n"), "[A]\r\nx=9\r\ny=3\r\n[A]\r\nx=2\r\n");
        // Every occurrence of a key in that section takes the value.
        assert_eq!(m("[A]\nx=1\nx=2\n", "[A]\nx=3\n"), "[A]\nx=3\nx=3\n");
        // A base without a final line end still gets one before what is added.
        assert_eq!(m("[A]\nx=1", "[B]\ny=2"), "[A]\nx=1\n\n[B]\ny=2\n");
        // Keys outside a section, blank and comment lines in the delta are ignored.
        assert_eq!(m("[A]\nx=1\n", "z=0\n; note\n\n[A]\nx=2\n"), "[A]\nx=2\n");
        // A line keeps what follows a `;`, and a UTF-8 mark hides no section.
        assert_eq!(m("[A]\nx=1\n", "\u{feff}[A]\nx=Go; now\n"), "[A]\nx=Go; now\n");
    }
}
