//! The parts of lib/tf2-game/audio/audio.test.ts that are about loading, loops, the cache and the tables.

mod audio_support;

use audio_support::Fake;
use source_client::audio::buffer_cache::BufferCache;
use source_client::audio::captions::{CompiledCaptions, VCCD_ID};
use source_client::audio::channels::*;
use source_client::audio::crc32::crc32;
use source_client::audio::engine::{AudioEmit, AudioEngine, AudioOptions, is_mobile_device};
use source_client::audio::index::{SoundEntry, SoundIndex};
use source_client::audio::loops::{EntityLoopSounds, LOOP_RETRY_INTERVAL, LateStartFilter};
use source_client::audio::scene_image::{SCENE_IMAGE_ID, SceneImage, scene_crc};
use source_client::audio::sounds::{SOUNDS, SURFACE_SOUNDS, SoundRange, find_sound, surface_sounds};

fn index() -> SoundIndex {
    let entry = |sha: &str, channel| SoundEntry {
        waves: vec![sha.to_owned()],
        volume: [1.0, 1.0],
        pitch: [100.0, 100.0],
        soundlevel: 75.0,
        channel,
    };
    let mut index = SoundIndex::default();
    index.entries.insert("Test.Shot".into(), entry("a", CHAN_WEAPON));
    index.entries.insert("Test.Voice".into(), entry("d", CHAN_VOICE));
    index.entries.insert("Test.Loop".into(), entry("c", CHAN_STATIC));
    index.loops.insert("c.mp3".into(), (0.25, None));
    index
}

fn engine() -> AudioEngine<Fake> {
    let mut audio = AudioEngine::new(Fake::new(), AudioOptions::new("tf2", || 0.0));
    audio.set_index(index());
    audio
}

#[test]
fn a_voice_waits_for_its_file_and_a_late_one_shot_is_dropped() {
    let mut audio = engine();
    audio.backend.loading = vec!["a".into(), "d".into()];
    let shot = audio.emit(AudioEmit::new("Test.Shot")).expect("a handle");
    let line = audio.emit(AudioEmit::new("Test.Voice")).expect("a handle");
    assert_eq!(audio.stats().pending, 2);
    audio.backend.time = 2.0;
    audio.backend.loading.clear();
    audio.update();
    assert!(!audio.is_playing(shot), "a shot two seconds late is not played");
    assert!(audio.is_playing(line), "speech is");
    assert_eq!(audio.stats().playing, 1);
}

#[test]
fn a_missing_file_ends_the_voice() {
    let mut audio = engine();
    audio.backend.loading = vec!["a".into()];
    let shot = audio.emit(AudioEmit::new("Test.Shot")).expect("a handle");
    audio.backend.loading.clear();
    audio.backend.missing = vec!["a".into()];
    audio.update();
    assert!(!audio.is_playing(shot));
    assert!(audio.backend.voices.is_empty());
    assert!(audio.emit(AudioEmit::new("Nothing.Here")).is_none());
    assert_eq!(audio.stats().missing, 1);
}

#[test]
fn entity_loops_follow_what_is_wanted() {
    let mut audio = engine();
    let mut loops = EntityLoopSounds::default();
    loops.update(&mut audio, [(3, "Test.Loop")], 0.0);
    assert_eq!((audio.stats().playing, loops.wanted(3)), (1, "Test.Loop"));
    loops.update(&mut audio, [(3, "Test.Loop")], 0.1);
    assert_eq!(audio.backend.voices.len(), 1);
    // Stolen or stopped: tried again, but not at once.
    audio.stop_all();
    loops.update(&mut audio, [(3, "Test.Loop")], LOOP_RETRY_INTERVAL - 0.1);
    assert_eq!(audio.stats().playing, 0);
    loops.update(&mut audio, [(3, "Test.Loop")], LOOP_RETRY_INTERVAL);
    assert_eq!(audio.stats().playing, 1);
    loops.update(&mut audio, [], 1.0);
    assert_eq!((audio.stats().playing, loops.len()), (0, 0));
}

#[test]
fn a_start_older_than_its_stop_is_dropped() {
    let mut late = LateStartFilter::new(0.015);
    late.stopped(4, "Weapon_Medigun.Healing", 100);
    assert!(!late.admits(4, "weapon_medigun.healing", 99));
    assert!(late.admits(4, "Weapon_Medigun.Healing", 100));
    assert!(late.admits(5, "Weapon_Medigun.Healing", 99));
    late.stopped(5, "x", 100 + 1000);
    assert!(late.admits(4, "Weapon_Medigun.Healing", 99), "forgotten after two seconds");
}

#[test]
fn the_cache_evicts_the_least_recently_used_unpinned() {
    let mut cache: BufferCache<()> = BufferCache::new(3 * 4000);
    let load = |cache: &mut BufferCache<()>, sha: &str| {
        assert!(cache.begin(sha));
        assert!(!cache.begin(sha), "one fetch for one sound");
        cache.finish(sha, Some(((), 4000)));
    };
    for sha in ["a", "b", "c"] {
        load(&mut cache, sha);
    }
    assert_eq!(cache.bytes(), 12000);
    cache.peek("a");
    load(&mut cache, "d");
    assert!(!cache.has("b") && cache.has("a") && cache.has("c") && cache.has("d"));
    cache.retain("c");
    load(&mut cache, "e");
    assert!(!cache.has("a") && cache.has("c"));
    cache.release("c");
    load(&mut cache, "b");
    assert!(cache.bytes() <= cache.max_bytes());
    // Over budget only while everything plays.
    let mut small: BufferCache<()> = BufferCache::new(4000);
    load(&mut small, "a");
    small.retain("a");
    load(&mut small, "b");
    assert_eq!(small.bytes(), 8000);
    small.release("a");
    assert_eq!(small.bytes(), 4000);
    // A failed load is not remembered.
    assert!(small.begin("z"));
    small.finish("z", None);
    assert!(small.begin("z"));
}

#[test]
fn channel_rules() {
    let slot = |entity, channel, looping| ChannelSlot { entity, channel, looping };
    let replaces = |a, b| replaces_on_channel(a, b);
    assert!(replaces(slot(Some(1), CHAN_WEAPON, false), slot(Some(1), CHAN_WEAPON, false)));
    assert!(!replaces(slot(Some(1), CHAN_WEAPON, false), slot(Some(2), CHAN_WEAPON, false)));
    assert!(!replaces(slot(Some(1), CHAN_AUTO, false), slot(Some(1), CHAN_AUTO, false)));
    assert!(!replaces(slot(Some(1), CHAN_STATIC, false), slot(Some(1), CHAN_STATIC, false)));
    assert!(!replaces(slot(Some(1), CHAN_WEAPON, true), slot(Some(1), CHAN_WEAPON, false)));
    assert!(replaces(slot(Some(1), CHAN_VOICE, false), slot(Some(1), CHAN_REPLACE, false)));
    assert!(!replaces(slot(None, CHAN_WEAPON, false), slot(None, CHAN_WEAPON, false)));
    assert_eq!(sound_group_of(CHAN_AUTO, Some("sound/music/a.mp3")), SoundGroup::Music);
    assert_eq!(sound_group_of(CHAN_VOICE2, None), SoundGroup::Voice);
    assert_eq!(sound_group_of(CHAN_WEAPON, Some("sound/ui/a.wav")), SoundGroup::Ui);
}

#[test]
fn compiled_captions_and_the_scene_image() {
    let words = |out: &mut Vec<u8>, w: &[u32]| w.iter().for_each(|w| out.extend(w.to_le_bytes()));
    let text: Vec<u8> = "Hi\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut dat = Vec::new();
    words(&mut dat, &[VCCD_ID, 1, 1, 64, 1, 36, crc32("a.token"), 0]);
    dat.extend(0u16.to_le_bytes());
    dat.extend((text.len() as u16).to_le_bytes());
    assert_eq!(dat.len(), 36);
    dat.extend(&text);
    let captions = CompiledCaptions::new(&dat).expect("a caption file");
    assert_eq!((captions.len(), captions.get("A.Token").as_deref()), (1, Some("Hi")));
    assert!(captions.get("other").is_none());
    assert!(CompiledCaptions::new(b"VCCD").is_err());

    let mut image = Vec::new();
    // header, one string offset, the string, one entry, its summary, its data
    words(&mut image, &[SCENE_IMAGE_ID, 2, 1, 1, 28, 24]);
    image.extend(b"s1\0\0");
    words(&mut image, &[scene_crc("scenes/a.vcd"), 56, 2, 44, 1500, 1, 0]);
    image.extend(b"ok");
    let image = SceneImage::new(&image).expect("an image");
    let summary = image.summary("SCENES\\A.vcd").expect("the scene");
    assert_eq!((summary.duration, summary.sounds.as_slice()), (1.5, ["s1".to_owned()].as_slice()));
    assert_eq!(image.data("scenes/a.vcd"), Some(b"ok".as_slice()));
}

#[test]
fn the_sound_tables() {
    assert_eq!((SOUNDS.len(), SURFACE_SOUNDS.len()), (842, 99));
    let touch = find_sound("ammopack.touch").expect("an entry");
    assert_eq!((touch.name, touch.channel), ("AmmoPack.Touch", CHAN_STATIC));
    assert_eq!(touch.soundlevel, SoundRange::One(0.0));
    assert_eq!(touch.waves, ["items/gunpickup2.wav"]);
    assert_eq!(surface_sounds("default").and_then(|s| s.step_left), Some("Default.StepLeft"));
}

#[test]
fn phones_are_told_from_desktops() {
    assert!(is_mobile_device("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)", 5));
    assert!(is_mobile_device("Mozilla/5.0 (Macintosh; Intel Mac OS X)", 5));
    assert!(!is_mobile_device("Mozilla/5.0 (Macintosh; Intel Mac OS X)", 0));
    assert!(!is_mobile_device("Mozilla/5.0 (X11; Linux x86_64)", 0));
}
