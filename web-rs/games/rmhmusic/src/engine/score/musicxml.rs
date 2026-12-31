//! `lib/rmhmusic/score/musicxml.ts`: MusicXML in and out, with the same small strict XML reader. The messages of a
//! refused file are the TypeScript's, which shows them as they are.

use super::schema::{
    Clef, Display, Dur, Event, Kind, Letter, MAX_EVENTS_PER_MEASURE, MAX_HEADS, MAX_MEASURES, Measure, Meta, NoteHead,
    Pitch, ScoreDoc, Tab, Tuplet,
};
use super::ties::tie_pairs;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const BAD: &str = "The file is not well-formed XML.";

#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<El>,
    text: String,
}

/// `\s` of a JavaScript pattern.
fn space(c: char) -> bool {
    c.is_whitespace() && c != '\u{85}' || c == '\u{feff}'
}

fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest[1..].find(';').map(|end| &rest[1..=end]);
        let value = entity.and_then(|e| {
            let all = |t: &str, ok: fn(u8) -> bool| !t.is_empty() && t.bytes().all(ok);
            let code = if let Some(hex) = e.strip_prefix("#x").filter(|h| all(h, |b| b.is_ascii_hexdigit())) {
                Some(u32::from_str_radix(hex, 16).unwrap_or(u32::MAX))
            } else {
                e.strip_prefix('#').filter(|d| all(d, |b| b.is_ascii_digit())).map(|d| d.parse().unwrap_or(u32::MAX))
            };
            if let Some(code) = code {
                return Some(char::from_u32(code).filter(|&c| c != '\0').map(String::from).unwrap_or_default());
            }
            all(e, |b| b.is_ascii_alphanumeric() || b == b'_').then(|| match e {
                "lt" => "<".into(),
                "gt" => ">".into(),
                "amp" => "&".into(),
                "quot" => "\"".into(),
                "apos" => "'".into(),
                _ => ["&", e, ";"].concat(),
            })
        });
        match (value, entity) {
            (Some(value), Some(entity)) => {
                out.push_str(&value);
                rest = &rest[entity.len() + 2..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The attributes, and where they end.
fn attributes(mut s: &str) -> (Vec<(String, String)>, &str) {
    let mut attrs = Vec::new();
    loop {
        let after = s.trim_start_matches(space);
        if after.len() == s.len() {
            return (attrs, s);
        }
        let end = after.find(|c: char| space(c) || matches!(c, '=' | '/' | '>')).unwrap_or(after.len());
        let (name, next) = after.split_at(end);
        let value = next.trim_start_matches(space).strip_prefix('=').map(|v| v.trim_start_matches(space));
        let quoted = value.and_then(|v| {
            let quote = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            v[1..].split_once(quote)
        });
        match quoted {
            Some((value, next)) if !name.is_empty() => {
                attrs.push((name.to_owned(), decode(value)));
                s = next;
            }
            _ => return (attrs, s),
        }
    }
}

enum Token<'a> {
    Skip,
    Data(&'a str),
    Close(&'a str),
    Open(El, bool),
    Text(&'a str),
}

fn token(s: &str) -> Option<(Token<'_>, &str)> {
    if !s.starts_with('<') {
        let end = s.find('<').unwrap_or(s.len());
        return Some((Token::Text(&s[..end]), &s[end..]));
    }
    if let Some((_, rest)) = s.strip_prefix("<!--").and_then(|r| r.split_once("-->")) {
        return Some((Token::Skip, rest));
    }
    if let Some((_, rest)) = s.strip_prefix("<?").and_then(|r| r.split_once("?>")) {
        return Some((Token::Skip, rest));
    }
    if let Some((data, rest)) = s.strip_prefix("<![CDATA[").and_then(|r| r.split_once("]]>")) {
        return Some((Token::Data(data), rest));
    }
    if let Some(r) = s.strip_prefix("</") {
        let end = r.find(|c: char| space(c) || c == '>')?;
        let (name, rest) = r.split_at(end);
        let rest = rest.trim_start_matches(space).strip_prefix('>')?;
        return (!name.is_empty()).then_some((Token::Close(name), rest));
    }
    let r = &s[1..];
    let end = r.find(|c: char| space(c) || matches!(c, '/' | '>' | '!' | '?'))?;
    if end == 0 {
        return None;
    }
    let (name, rest) = r.split_at(end);
    let (attrs, rest) = attributes(rest);
    let rest = rest.trim_start_matches(space);
    let (closed, rest) = match rest.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let rest = rest.strip_prefix('>')?;
    Some((Token::Open(El { name: name.to_owned(), attrs, ..El::default() }, closed), rest))
}

fn has_declaration(xml: &str) -> bool {
    let has = |word: &[u8]| xml.as_bytes().windows(word.len()).any(|w| w.eq_ignore_ascii_case(word));
    has(b"<!DOCTYPE") || has(b"<!ENTITY")
}

fn parse_xml(xml: &str) -> Result<El, &'static str> {
    if xml.encode_utf16().count() > MAX_BYTES {
        return Err("The file is too large (2 MB at most).");
    }
    if has_declaration(xml) {
        return Err("Files with a DOCTYPE or entity declarations are not accepted.");
    }
    // The stack's bottom is the root that holds the document.
    let mut stack = vec![El { name: "#root".into(), ..El::default() }];
    let mut rest = xml;
    while !rest.is_empty() {
        let (token, next) = token(rest).ok_or(BAD)?;
        rest = next;
        match token {
            Token::Skip => {}
            Token::Data(data) => stack.last_mut().ok_or(BAD)?.text.push_str(data),
            Token::Text(text) => stack.last_mut().ok_or(BAD)?.text.push_str(&decode(text)),
            Token::Close(name) => {
                if stack.len() < 2 || stack.last().is_none_or(|top| top.name != name) {
                    return Err(BAD);
                }
                let done = stack.pop().ok_or(BAD)?;
                stack.last_mut().ok_or(BAD)?.kids.push(done);
            }
            Token::Open(el, closed) => {
                if stack.len() > MAX_DEPTH {
                    return Err("The file is nested too deeply.");
                }
                if closed {
                    stack.last_mut().ok_or(BAD)?.kids.push(el);
                } else {
                    stack.push(el);
                }
            }
        }
    }
    if stack.len() != 1 {
        return Err(BAD);
    }
    let root = stack.pop().ok_or(BAD)?;
    root.kids.into_iter().next().ok_or("The file is empty.")
}

fn child<'a>(e: Option<&'a El>, name: &str) -> Option<&'a El> {
    e?.kids.iter().find(|k| k.name == name)
}

fn kids<'a>(e: Option<&'a El>, name: &'a str) -> impl Iterator<Item = &'a El> {
    e.into_iter().flat_map(|e| &e.kids).filter(move |k| k.name == name)
}

fn txt<'a>(e: Option<&'a El>, name: &str) -> Option<&'a str> {
    child(e, name).map(|c| c.text.trim_matches(space))
}

/// `Number()` of what a file holds.
fn number(s: &str) -> f64 {
    let s = s.trim_matches(space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if s.get(..2).is_some_and(|p| p.eq_ignore_ascii_case(prefix)) {
            return u64::from_str_radix(&s[2..], radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    if unsigned == "Infinity" {
        return if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return f64::NAN;
    }
    s.parse().unwrap_or(f64::NAN)
}

fn num(e: Option<&El>, name: &str) -> Option<f64> {
    txt(e, name).filter(|v| !v.is_empty()).map(number)
}

/// `||`: a number that is neither 0 nor NaN.
fn truthy(n: Option<f64>) -> Option<f64> {
    n.filter(|n| *n != 0.0 && !n.is_nan())
}

fn step(name: &str) -> Option<Letter> {
    Letter::ALL.into_iter().find(|l| l.name() == name)
}

fn type_of(name: &str) -> Option<Dur> {
    let names = ["whole", "half", "quarter", "eighth", "16th", "32nd", "64th"];
    names.iter().position(|n| *n == name).map(|i| Dur::ALL[i])
}

/// Nearest plain duration for a length in quarter notes (when a file omits `<type>`).
fn duration_of(beats: f64) -> Option<(Dur, i32)> {
    Dur::ALL.into_iter().find_map(|dur| {
        [1.0, 1.5, 1.75].iter().position(|k| (beats - dur.beats() * k).abs() < 1e-6).map(|dots| (dur, dots as i32))
    })
}

fn head_of(p: &El, note: &El, tie_start: bool) -> NoteHead {
    let p = Some(p);
    let alter = num(p, "alter").unwrap_or(0.0);
    let alter = if alter > 0.0 {
        1
    } else if alter < 0.0 {
        -1
    } else {
        0
    };
    let octave = num(p, "octave").unwrap_or(4.0).clamp(0.0, 8.0) as i32;
    let tech = child(child(Some(note), "notations"), "technical");
    let string = truthy(num(tech, "string"));
    let tab = match (string, num(tech, "fret")) {
        (Some(string), Some(fret)) if string <= 8.0 && (0.0..=30.0).contains(&fret) => {
            Some(Tab { string: string as i32, fret: fret as i32 })
        }
        _ => None,
    };
    NoteHead {
        pitch: Pitch { letter: txt(p, "step").and_then(step).unwrap_or(Letter::C), alter, octave },
        tab,
        tie_next: tie_start.then_some(true),
    }
}

pub struct Parsed {
    pub doc: ScoreDoc,
    pub warnings: Vec<String>,
}

pub fn parse_music_xml(xml: &str) -> Result<Parsed, &'static str> {
    let top = parse_xml(xml)?;
    if top.name != "score-partwise" {
        return Err("Only \"partwise\" MusicXML scores are supported.");
    }
    let mut warnings = Vec::new();
    let parts: Vec<&El> = kids(Some(&top), "part").collect();
    let Some(part) = parts.first().copied() else { return Err("The file has no music in it.") };
    if parts.len() > 1 {
        warnings.push(format!("The file has {} parts; only the first was imported.", parts.len()));
    }
    let mut meta = Meta {
        fifths: 0,
        beats: 4,
        beat_type: 4,
        bpm: 90,
        pickup: 0.0,
        tuning: vec![40, 45, 50, 55, 59, 64],
        capo: 0,
        clef: Clef::Treble,
        display: Display::Staff,
    };
    let mut measures: Vec<Measure> = Vec::new();
    let mut divisions = 1.0;
    let mut skipped: Vec<&str> = Vec::new();
    let mut skip = |what: &'static str| {
        if !skipped.contains(&what) {
            skipped.push(what);
        }
    };
    for m in kids(Some(part), "measure") {
        if measures.len() >= MAX_MEASURES {
            warnings.push(format!("Only the first {MAX_MEASURES} measures were imported."));
            break;
        }
        let mut events: Vec<Event> = Vec::new();
        let mut last_note: Option<usize> = None;
        let mut pending_chord = String::new();
        for e in &m.kids {
            let e = Some(e);
            let Some(el) = e else { continue };
            match el.name.as_str() {
                "attributes" => {
                    divisions = truthy(num(e, "divisions")).unwrap_or(divisions);
                    if let Some(key) = num(child(e, "key"), "fifths").filter(|k| !k.is_nan()) {
                        meta.fifths = key.clamp(-7.0, 7.0) as i32;
                    }
                    let time = child(e, "time");
                    let beats = truthy(num(time, "beats"));
                    let kind = truthy(num(time, "beat-type"));
                    match (beats, kind) {
                        (Some(b), Some(bt)) if [2.0, 4.0, 8.0, 16.0].contains(&bt) => {
                            meta.beats = b.min(16.0) as i32;
                            meta.beat_type = bt as i32;
                        }
                        _ if time.is_some() => skip("an unsupported time signature"),
                        _ => {}
                    }
                    if let Some(clef) = child(e, "clef") {
                        let clef = Some(clef);
                        meta.clef = if txt(clef, "sign") == Some("F") {
                            Clef::Bass
                        } else if num(clef, "clef-octave-change") == Some(-1.0) {
                            Clef::Treble8
                        } else {
                            Clef::Treble
                        };
                    }
                    let details = child(e, "staff-details");
                    let strings: Vec<&El> = kids(details, "staff-tuning").collect();
                    if (4..=8).contains(&strings.len()) && txt(details, "staff-lines") != Some("5") {
                        let tuning: Vec<Option<i32>> = strings
                            .iter()
                            .map(|s| {
                                let s = Some(*s);
                                let letter = txt(s, "tuning-step").and_then(step)?;
                                let octave = num(s, "tuning-octave")?;
                                let midi = f64::from(letter.pc())
                                    + 12.0 * (octave + 1.0)
                                    + num(s, "tuning-alter").unwrap_or(0.0);
                                midi.is_finite().then_some(midi as i32)
                            })
                            .collect();
                        if let Some(tuning) = tuning.into_iter().collect() {
                            meta.tuning = tuning;
                            meta.display = Display::Both;
                        }
                    }
                }
                "direction" => {
                    let tempo = child(e, "sound")
                        .and_then(|s| s.attrs.iter().rev().find(|(n, _)| n == "tempo"))
                        .map_or(f64::NAN, |(_, v)| number(v));
                    if measures.is_empty() && tempo.is_finite() && tempo > 0.0 {
                        meta.bpm = (tempo + 0.5).floor().clamp(20.0, 300.0) as i32;
                    }
                }
                "note" => {
                    if child(e, "grace").is_some() {
                        skip("grace notes");
                        continue;
                    }
                    let is_chord = child(e, "chord").is_some();
                    let ties = kids(e, "tie").any(|t| t.attrs.iter().any(|(n, v)| n == "type" && v == "start"));
                    if is_chord && let Some(last) = last_note {
                        if let Some(p) = child(e, "pitch")
                            && events[last].heads.len() < MAX_HEADS
                        {
                            events[last].heads.push(head_of(p, el, ties));
                        }
                        continue;
                    }
                    let dots = kids(e, "dot").count().min(2) as i32;
                    let (dur, dots) = match txt(e, "type").and_then(type_of) {
                        Some(dur) => (dur, dots),
                        None => match duration_of(num(e, "duration").unwrap_or(0.0) / divisions) {
                            Some(guess) => guess,
                            None => {
                                skip("notes with an unusual length");
                                continue;
                            }
                        },
                    };
                    let tm = child(e, "time-modification");
                    let tuplet = match (truthy(num(tm, "actual-notes")), truthy(num(tm, "normal-notes"))) {
                        (Some(a), Some(n)) => Some(Tuplet { actual: a as i32, normal: n as i32 }),
                        _ => None,
                    };
                    if events.len() >= MAX_EVENTS_PER_MEASURE {
                        skip("measures with too many notes");
                        continue;
                    }
                    if child(e, "rest").is_some() {
                        events.push(Event { kind: Kind::Rest, dur, dots, tuplet, ..Event::default() });
                        last_note = None;
                    } else {
                        let Some(p) = child(e, "pitch") else {
                            skip("unpitched notes");
                            continue;
                        };
                        let chord = Some(std::mem::take(&mut pending_chord)).filter(|c| !c.is_empty());
                        let heads = vec![head_of(p, el, ties)];
                        events.push(Event { kind: Kind::Note, heads, dur, dots, tuplet, chord });
                        last_note = Some(events.len() - 1);
                    }
                }
                "harmony" => {
                    let root = child(e, "root");
                    if let Some(step) = txt(root, "root-step").filter(|s| !s.is_empty()) {
                        let alter = match num(root, "root-alter") {
                            Some(1.0) => "#",
                            Some(-1.0) => "b",
                            _ => "",
                        };
                        let kind = child(e, "kind")
                            .and_then(|k| k.attrs.iter().rev().find(|(n, _)| n == "text"))
                            .map_or("", |(_, v)| v.as_str());
                        let mut units = 0;
                        pending_chord = [step, alter, kind]
                            .concat()
                            .chars()
                            .take_while(|c| {
                                units += c.len_utf16();
                                units <= 16
                            })
                            .collect();
                    }
                }
                _ => {}
            }
        }
        measures.push(Measure { events });
    }
    if measures.is_empty() {
        return Err("The file has no measures.");
    }
    for s in skipped {
        warnings.push(format!("Skipped {s}."));
    }
    Ok(Parsed { doc: ScoreDoc { v: 1, meta, measures }, warnings })
}

fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '<' | '>' | '&' | '"' | '\'') {
            out.push_str(&format!("&#{};", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Per quarter: enough for 64ths and triplets of 16ths.
const DIVISIONS: i32 = 16;

pub fn to_music_xml(doc: &ScoreDoc, title: &str, composer: &str) -> String {
    let meta = &doc.meta;
    let mut out: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".into(),
        "<score-partwise version=\"3.1\">".into(),
        format!("<work><work-title>{}</work-title></work>", esc(title)),
        format!("<identification><creator type=\"composer\">{}</creator></identification>", esc(composer)),
        "<part-list><score-part id=\"P1\"><part-name>Part</part-name></score-part></part-list>".into(),
        "<part id=\"P1\">".into(),
    ];
    let ties = tie_pairs(doc);
    for (i, m) in doc.measures.iter().enumerate() {
        out.push(format!("<measure number=\"{}\">", i + 1));
        if i == 0 {
            let bass = meta.clef == Clef::Bass;
            let octave = if meta.clef == Clef::Treble8 { "<clef-octave-change>-1</clef-octave-change>" } else { "" };
            let mut staff = String::new();
            if meta.display != Display::Staff {
                staff = format!("<staff-details><staff-lines>{}</staff-lines>", meta.tuning.len());
                for (k, midi) in meta.tuning.iter().enumerate() {
                    let pc = midi.rem_euclid(12) as usize;
                    let step = ["C", "C", "D", "D", "E", "F", "F", "G", "G", "A", "A", "B"][pc];
                    let alter = if [1, 3, 6, 8, 10].contains(&pc) { "<tuning-alter>1</tuning-alter>" } else { "" };
                    staff.push_str(&format!(
                        "<staff-tuning line=\"{}\"><tuning-step>{step}</tuning-step>{alter}<tuning-octave>{}</tuning-octave></staff-tuning>",
                        k + 1,
                        midi.div_euclid(12) - 1
                    ));
                }
                staff.push_str("</staff-details>");
            }
            out.push(format!(
                "<attributes><divisions>{DIVISIONS}</divisions><key><fifths>{}</fifths></key><time><beats>{}</beats><beat-type>{}</beat-type></time><clef><sign>{}</sign><line>{}</line>{octave}</clef>{staff}</attributes>",
                meta.fifths,
                meta.beats,
                meta.beat_type,
                if bass { "F" } else { "G" },
                if bass { 4 } else { 2 },
            ));
            out.push(format!(
                "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{0}</per-minute></metronome></direction-type><sound tempo=\"{0}\"/></direction>",
                meta.bpm
            ));
        }
        for (ei, e) in m.events.iter().enumerate() {
            let beats = e.dur.beats()
                * [1.0, 1.5, 1.75][e.dots.clamp(0, 2) as usize]
                * e.tuplet.map_or(1.0, |t| f64::from(t.normal) / f64::from(t.actual));
            let duration = (beats * f64::from(DIVISIONS) + 0.5).floor().max(1.0);
            let mut typed = format!(
                "<type>{}</type>",
                ["whole", "half", "quarter", "eighth", "16th", "32nd", "64th"][e.dur as usize]
            );
            typed.push_str(&"<dot/>".repeat(e.dots.max(0) as usize));
            if let Some(t) = e.tuplet {
                typed.push_str(&format!(
                    "<time-modification><actual-notes>{}</actual-notes><normal-notes>{}</normal-notes></time-modification>",
                    t.actual, t.normal
                ));
            }
            let tail = format!("<duration>{duration}</duration>");
            if e.kind == Kind::Rest {
                out.push(format!("<note><rest/>{tail}{typed}</note>"));
                continue;
            }
            if let Some(chord) = e.chord.as_deref().filter(|c| !c.is_empty()) {
                let mut chars = chord.chars();
                let first = chars.next().unwrap_or('C');
                let second = chars.next();
                let alter = match second {
                    Some('#') => "<root-alter>1</root-alter>",
                    Some('b') => "<root-alter>-1</root-alter>",
                    _ => "",
                };
                let matched = if ('A'..='G').contains(&first) {
                    1 + usize::from(matches!(second, Some('#' | 'b')))
                } else {
                    first.len_utf8()
                };
                out.push(format!(
                    "<harmony><root><root-step>{}</root-step>{alter}</root><kind text=\"{}\">other</kind></harmony>",
                    esc(&first.to_string()),
                    esc(&chord[matched..])
                ));
            }
            for (k, h) in e.heads.iter().enumerate() {
                let stop = ties.iter().any(|t| (t.to.measure, t.to.event, t.to.head) == (i, ei, k));
                let start = ties.iter().any(|t| (t.from.measure, t.from.event, t.from.head) == (i, ei, k));
                let chord = if k > 0 { "<chord/>" } else { "" };
                let alter =
                    if h.pitch.alter != 0 { format!("<alter>{}</alter>", h.pitch.alter) } else { String::new() };
                let mut note = format!(
                    "<note>{chord}<pitch><step>{}</step>{alter}<octave>{}</octave></pitch>{tail}",
                    h.pitch.letter.name(),
                    h.pitch.octave
                );
                if stop {
                    note.push_str("<tie type=\"stop\"/>");
                }
                if start {
                    note.push_str("<tie type=\"start\"/>");
                }
                note.push_str(&typed);
                if stop || start || h.tab.is_some() {
                    note.push_str("<notations>");
                    if stop {
                        note.push_str("<tied type=\"stop\"/>");
                    }
                    if start {
                        note.push_str("<tied type=\"start\"/>");
                    }
                    if let Some(t) = h.tab {
                        note.push_str(&format!(
                            "<technical><string>{}</string><fret>{}</fret></technical>",
                            t.string, t.fret
                        ));
                    }
                    note.push_str("</notations>");
                }
                note.push_str("</note>");
                out.push(note);
            }
        }
        out.push("</measure>".into());
    }
    out.push("</part>".into());
    out.push("</score-partwise>".into());
    out.join("\n")
}
