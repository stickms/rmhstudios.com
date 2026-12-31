// Written by `trace/credits.ts`; do not edit.
use super::credits::Credit;

#[rustfmt::skip]
pub static CREDITS: &[Credit] = &[
    Credit {
        id: r#"salamander"#,
        work: r#"Salamander Grand Piano V3 (Yamaha C5)"#,
        author: r#"Alexander Holm"#,
        licence: r#"Creative Commons Attribution 3.0 Unported (CC BY 3.0)"#,
        licence_url: Some(r#"https://creativecommons.org/licenses/by/3.0/"#),
        source_url: r#"https://archive.org/details/SalamanderGrandPianoV3"#,
        fetched_from: Some(r#"https://github.com/sfzinstruments/SalamanderGrandPiano"#),
        note: Some(r#"SFZ mapping by kinwie (sfzinstruments)."#),
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/). Each note is retuned with the upstream "Retuned" table."#,
        licence_text: None,
        sounds: &[r#"piano"#],
    },
    Credit {
        id: r#"ella-gitauru"#,
        work: r#"Ella Gitauru 5.26.04, from "Blue Jeans and Moonbeams" (a Fender DG8S steel-string acoustic guitar)"#,
        author: r#"Malaclypse the Younger"#,
        licence: r#"MIT License (with the author’s added sentence on attributing alterations)"#,
        licence_url: None,
        source_url: r#"https://sfzinstruments.github.io/guitars/"#,
        fetched_from: None,
        note: None,
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/). Fretted notes are restored to their played pitch. These alterations are made by RMH Studios."#,
        licence_text: Some(r#"MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software. Additionally, all alterations which are distributed are to be attributed to the person or organization making them.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."#),
        sounds: &[r#"guitar"#],
    },
    Credit {
        id: r#"vsco"#,
        work: r#"VS Chamber Orchestra: Community Edition (solo violin, cello section, flute, clarinet, oboe)"#,
        author: r#"Versilian Studios LLC"#,
        licence: r#"CC0 1.0 Universal (public domain dedication)"#,
        licence_url: Some(r#"https://creativecommons.org/publicdomain/zero/1.0/"#),
        source_url: r#"https://github.com/sgossner/VSCO-2-CE"#,
        fetched_from: None,
        note: Some(r#"Recorded by Sam Gossner and Simon Dalzell."#),
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/)."#,
        licence_text: None,
        sounds: &[r#"violin"#, r#"flute"#, r#"cello"#, r#"clarinet"#, r#"oboe"#],
    },
    Credit {
        id: r#"freepats-guitar"#,
        work: r#"Spanish Classical Guitar (FreePats, version 2019-06-18)"#,
        author: r#"Roberto (roberto@zenvoid.org), for the FreePats project"#,
        licence: r#"CC0 1.0 Universal (public domain dedication)"#,
        licence_url: Some(r#"https://creativecommons.org/publicdomain/zero/1.0/"#),
        source_url: r#"https://freepats.zenvoid.org/Guitar/acoustic-guitar.html"#,
        fetched_from: None,
        note: Some(r#"Recorded from a Spanish classical (nylon-string) guitar in 2008."#),
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/)."#,
        licence_text: None,
        sounds: &[r#"guitar-nylon"#],
    },
    Credit {
        id: r#"freepats-ukulele"#,
        work: r#"Ukulele (FreePats, version 2026-08-11; a Flight Fireball tenor ukulele)"#,
        author: r#"Mateusz Dąbrowski, offered to the FreePats project"#,
        licence: r#"CC0 1.0 Universal (public domain dedication)"#,
        licence_url: Some(r#"https://creativecommons.org/publicdomain/zero/1.0/"#),
        source_url: r#"https://freepats.zenvoid.org/GuitarFamily/ukulele.html"#,
        fetched_from: Some(r#"https://github.com/freepats/ukulele1/releases/tag/2026-08-11"#),
        note: None,
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/)."#,
        licence_text: None,
        sounds: &[r#"ukulele"#],
    },
    Credit {
        id: r#"vcsl-organ"#,
        work: r#"Versilian Community Sample Library: Pipe Organ (quiet stop, manual III)"#,
        author: r#"Simon Dalzell (Ivy Audio) and Versilian Studios LLC"#,
        licence: r#"CC0 1.0 Universal (public domain dedication)"#,
        licence_url: Some(r#"https://creativecommons.org/publicdomain/zero/1.0/"#),
        source_url: r#"https://github.com/sgossner/VCSL"#,
        fetched_from: None,
        note: Some(r#"Organ sampled by Simon Dalzell of Ivy Audio, winter 2015-16. Credit to both is encouraged by the library."#),
        changes: r#"Converted by RMH Studios: one dynamic layer, trimmed, faded, mixed to mono, loudness matched and encoded as 64 kbps MP3. The build script and its pinned sources are in the RMH Studios repository (scripts/rmhmusic/)."#,
        licence_text: None,
        sounds: &[r#"organ"#],
    },
];
