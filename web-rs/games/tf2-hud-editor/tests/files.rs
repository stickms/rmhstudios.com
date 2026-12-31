//! The files, the outline, the changes, the problems, the assets, the zip and the match.

mod common;

use common::{HEALTH, base, bring, commands, device, edit, editor};
use kit::headless::Stage;
use serde_json::{Value, json};
use tf2_hud::view::{Behind, Filter, Tab};
use tf2_hud_editor::files::{Ask, Msg as File};
use tf2_hud_editor::{Editor, Msg, Over, assets, diff, export, io, outline, problems, test};

const PAGE: &str = "/tf2/hud-editor/editor";

fn stage() -> Stage<Editor> {
    editor(None, PAGE)
}

fn on(stage: &mut Stage<Editor>, tab: Tab) {
    stage.send(Msg::Tab(tab));
}

/// Files that a reader picked, as the browser's part gives them.
fn pick(stage: &mut Stage<Editor>, whose: &str, files: &[(&str, &[u8])]) {
    for (at, (_, bytes)) in files.iter().enumerate() {
        io::put(&assets::picked(at), bytes.to_vec());
    }
    let said: Vec<Value> = files.iter().map(|(name, bytes)| json!([name, bytes.len()])).collect();
    device(stage, &format!("{whose}:picked"), json!(said));
}

/// The batch of files that was asked for last. Those in `lost` cannot be had.
fn batch(stage: &mut Stage<Editor>, lost: &[&str]) -> usize {
    let asked = commands(stage, "many").pop().unwrap();
    let files = asked[1].as_array().unwrap().clone();
    for file in &files {
        let path = file[0].as_str().unwrap();
        if let Some(bytes) = base(path).filter(|_| !lost.contains(&path)) {
            io::put(path, bytes);
        }
    }
    device(stage, "many", asked[0].clone());
    stage.wait(1.0);
    files.len()
}

fn name(stage: &mut Stage<Editor>, ask: Ask, path: &str, to: &str) {
    stage.send(Msg::Files(File::Menu(path.into(), "10 20".into())));
    assert!(stage.html.contains("role=\"menu\"") && stage.html.contains("data-at=\"10 20\""));
    stage.press(&Msg::Files(File::Ask(ask, path.into())));
    assert!(!stage.html.contains("role=\"menu\"") && stage.html.contains("id=\"file-name\""));
    stage.send(Msg::Files(File::Name(to.into())));
    stage.press(&Msg::Files(File::Submit));
    bring(stage);
    stage.wait(1.0);
}

#[test]
fn the_tree_folds_opens_and_searches() {
    let mut stage = stage();
    let first = stage.html.matches("tf2hud-tree-row").count();
    assert!(stage.html.contains(">resource</span>") && stage.html.contains("data-seen"));
    stage.press(&Msg::Files(File::Fold("resource/ui/".into())));
    assert!(stage.html.matches("tf2hud-tree-row").count() < first);
    // Folders come first, in the order the game's guides have them, and nothing of the browser game's own files.
    let at = |stage: &Stage<Editor>, name: &str| stage.html.find(&format!(">{name}</span>"));
    assert!(at(&stage, "resource") < at(&stage, "scripts") && at(&stage, "scripts") < at(&stage, "materials"));
    assert!(at(&stage, "cfg").is_none() && at(&stage, "hl2").is_none());

    stage.send(Msg::Files(File::Typed("HudPlayerHealth".into())));
    stage.press(&Msg::Files(File::Open(HEALTH.into())));
    assert_eq!(stage.game.core.active.as_deref(), Some(HEALTH));
    assert!(stage.html.contains("data-active=\"true\""));
    // Twice, soon after each other: the preview shows the file alone.
    stage.press(&Msg::Files(File::Open(HEALTH.into())));
    bring(&mut stage);
    stage.wait(1.0);
    assert_eq!(stage.game.core.tour.page, format!("file:{HEALTH}"));
    stage.send(Msg::Files(File::Typed("no such".into())));
    assert!(stage.html.contains("No files match."));
}

#[test]
fn more_rows_are_drawn_as_their_end_comes_near() {
    let mut stage = stage();
    let rows = |stage: &Stage<Editor>| stage.html.matches("id=\"more:").count();
    let first = rows(&stage);
    stage.send(Msg::Files(File::More));
    assert_eq!(rows(&stage), first * 2);
}

#[test]
fn a_file_is_made_copied_moved_deleted_and_brought_back() {
    let mut stage = stage();
    stage.press(&Msg::Files(File::Ask(Ask::New, "resource/ui/".into())));
    stage.send(Msg::Files(File::Done("resource/ui/mine.res".into())));
    assert_eq!(stage.game.core.text("resource/ui/mine.res").as_deref(), Some(""));
    assert_eq!(stage.game.core.active.as_deref(), Some("resource/ui/mine.res"));

    stage.send(Msg::Files(File::Typed("hudplayerhealth".into())));
    name(&mut stage, Ask::Duplicate, HEALTH, "resource/ui/copy.res");
    let own = stage.game.core.text(HEALTH).unwrap();
    assert_eq!(stage.game.core.text("resource/ui/copy.res"), Some(own.clone()));

    name(&mut stage, Ask::Rename, HEALTH, "resource/ui/moved.res");
    assert!(!stage.game.core.has(HEALTH));
    assert_eq!(stage.game.core.text("resource/ui/moved.res"), Some(own));
    stage.send(Msg::Files(File::Filter(Filter::Modified)));
    stage.send(Msg::Files(File::Typed(String::new())));
    assert!(
        stage.html.contains("line-through") && stage.html.contains(">A</span>") && stage.html.contains(">D</span>")
    );
    // It is gone from the HUD, and the game's own can come back.
    stage.send(Msg::Files(File::Menu(HEALTH.into(), String::new())));
    stage.press(&Msg::Files(File::Revert(HEALTH.into())));
    assert!(stage.game.core.has(HEALTH));

    stage.send(Msg::Files(File::Menu("resource/ui/mine.res".into(), String::new())));
    stage.press(&Msg::Files(File::Delete("resource/ui/mine.res".into())));
    stage.press(&Msg::Files(File::DeleteYes));
    assert!(!stage.game.core.has("resource/ui/mine.res") && !stage.html.contains("aria-modal"));
}

#[test]
fn a_folder_moves_with_all_that_is_in_it() {
    let mut stage = stage();
    let inside = |stage: &Stage<Editor>, folder: &str| {
        stage.game.core.paths().iter().filter(|path| path.starts_with(folder)).count()
    };
    let count = inside(&stage, "resource/ui/build_menu/");
    assert!(count > 1);
    name(&mut stage, Ask::Rename, "resource/ui/build_menu/", "resource/ui/build");
    assert_eq!((inside(&stage, "resource/ui/build_menu/"), inside(&stage, "resource/ui/build/")), (0, count));
}

#[test]
fn a_bad_name_is_refused_and_a_known_one_keeps_its_text() {
    let mut stage = stage();
    stage.send(Msg::Files(File::Ask(Ask::New, String::new())));
    stage.send(Msg::Files(File::Done("../up.res".into())));
    assert!(stage.html.contains("Invalid path: ../up.res") && stage.game.core.project.overlay.is_empty());
    stage.send(Msg::Files(File::Ask(Ask::New, String::new())));
    stage.send(Msg::Files(File::Done(HEALTH.into())));
    assert!(stage.game.core.project.overlay.is_empty());
}

#[test]
fn a_file_of_the_game_is_fetched_before_it_is_given() {
    let mut stage = stage();
    let path = "resource/ui/build_menu/hudmenuengybuild.res";
    assert!(base(path).is_some() && stage.game.core.bytes(path).is_none());
    stage.send(Msg::Files(File::Download(path.into())));
    bring(&mut stage);
    stage.wait(1.0);
    assert_eq!(commands(&mut stage, "assets:give").len(), 1);
    assert_eq!(io::take("give"), base(path));
}

#[test]
fn picked_files_go_where_the_author_says() {
    let mut stage = stage();
    let big = vec![0; 70 * 1024];
    let files: [(&str, &[u8]); 4] =
        [("My Font.TTF", b"font"), ("notes.txt", b"\"a\" \"b\""), ("big.vmt", &big), ("x.png", b"png")];
    pick(&mut stage, "files", &files);
    for to in ["resource/my_font.ttf", "scripts/notes.txt", "materials/vgui/custom/big.vmt"] {
        assert!(stage.html.contains(&format!("value=\"{to}\"")), "{to}");
    }
    stage.send(Msg::Files(File::Upload(assets::Up::To(3, "..".into()))));
    stage.press(&Msg::Files(File::Upload(assets::Up::Add)));
    let core = &stage.game.core;
    assert_eq!(core.bytes("resource/my_font.ttf").as_deref(), Some(&b"font"[..]));
    assert_eq!(core.text("scripts/notes.txt").as_deref(), Some("\"a\" \"b\""));
    assert_eq!(core.project.overlay.len(), 2);
    assert!(stage.html.contains("Invalid path: ..") && stage.html.contains("big.vmt is larger than 64 KB"));
    assert!(stage.html.contains("2 file(s) added") && !stage.html.contains("aria-modal"));
}

#[test]
fn a_file_that_is_there_is_replaced_only_by_one_that_was_picked() {
    let mut stage = stage();
    pick(&mut stage, "files", &[("hudplayerhealth.res", b"\"a\" { }")]);
    stage.press(&Msg::Files(File::Upload(assets::Up::Add)));
    assert_eq!(stage.game.core.text(common::HEALTH).as_deref(), Some("\"a\" { }"));
    stage.send(Msg::Files(File::Copied("resource/clientscheme.res".into(), common::HEALTH.into())));
    assert_eq!(stage.game.core.text(common::HEALTH).as_deref(), Some("\"a\" { }"));
    assert!(stage.html.contains("There is already a file at resource/ui/hudplayerhealth.res."));
}

#[test]
fn the_outline_picks_hides_and_leads_to_the_source() {
    let mut stage = stage();
    stage.send(Msg::Outlined(true));
    let panel = stage.game.core.scene().unwrap().nodes.iter().find(|panel| panel.shown).unwrap().clone();
    let pick = Msg::Outline(outline::Msg::Pick(panel.id.clone()));
    stage.press(&pick);
    assert_eq!(stage.game.core.picked, std::slice::from_ref(&panel.id));
    assert!(stage.game.core.jump.is_none());
    stage.press(&pick);
    let jump = stage.game.core.jump.clone().unwrap();
    assert_eq!((jump.0, jump.1), (panel.file.clone(), panel.source.start));

    stage.press(&Msg::Outline(outline::Msg::Show(panel.id.clone(), false)));
    assert!(!stage.game.core.panel(&panel.id).unwrap().shown);
    stage.press(&Msg::Outline(outline::Msg::Reset));
    assert!(stage.game.core.panel(&panel.id).unwrap().shown);
    stage.send(Msg::Outline(outline::Msg::Over(panel.id.clone())));
    assert_eq!(stage.game.core.hover, Some(panel.id));
    stage.send(Msg::Outline(outline::Msg::Over(String::new())));
    assert_eq!(stage.game.core.hover, None);
}

#[test]
fn the_changes_are_shown_line_by_line() {
    let mut stage = stage();
    on(&mut stage, Tab::Diff);
    assert!(stage.html.contains("No changes from the TF2 Default HUD yet."));
    edit(&mut stage, HEALTH, "\"xpos\"", "\"xpos\" // here\n\t\t");
    bring(&mut stage);
    assert!(
        stage.html.contains("tf2hud-diff-add") && stage.html.contains("tf2hud-diff-del") && stage.html.contains("⋯")
    );
    assert!(
        stage.html.contains("M · resource/ui/hudplayerhealth.res")
            && stage.html.contains(">+2<")
            && stage.html.contains(">−1<")
    );
    let rows = stage.html.matches("<tr").count();
    stage.send(Msg::Diff(diff::Msg::Whole(true)));
    assert!(stage.html.matches("<tr").count() > rows && !stage.html.contains("⋯"));
    // Opens at the line that is another.
    let text = stage.game.core.text(HEALTH).unwrap();
    let line = text[..text.find("// here").unwrap()].matches('\n').count() + 1;
    stage.press(&Msg::Diff(diff::Msg::Go(HEALTH.into(), line)));
    let (_, at, _) = stage.game.core.jump.clone().unwrap();
    assert!(text[at..].split('\n').next().unwrap().contains("// here"));
    stage.press(&Msg::Diff(diff::Msg::Revert(HEALTH.into())));
    assert!(stage.game.core.project.overlay.is_empty());
}

#[test]
fn a_problem_is_shown_and_handed_to_the_assistant() {
    let mut stage = stage();
    on(&mut stage, Tab::Problems);
    assert!(stage.html.contains("No problems in your changed files."));
    edit(&mut stage, HEALTH, "\"font\"", "\"font\" \"NoSuchFont\"\n\"x\"");
    let at = stage.game.core.issues().iter().position(|issue| issue.message.contains("NoSuchFont")).unwrap();
    let issue = stage.game.core.issues()[at].clone();
    assert!(stage.html.contains(&issue.path));
    stage.press(&Msg::Problems(problems::Msg::Go(issue.path.clone(), issue.at.unwrap_or(0))));
    assert_eq!(stage.game.core.active.as_deref(), Some(HEALTH));
    stage.press(&Msg::Problems(problems::Msg::Mend(issue.path, at)));
    assert_eq!(stage.game.core.prefs.right_tab, Tab::Assistant);

    // It is in the list of files with problems too.
    stage.send(Msg::Files(File::Filter(Filter::Problems)));
    assert!(stage.html.contains("aria-label=\"Has "));

    on(&mut stage, Tab::Problems);
    stage.send(Msg::Problems(problems::Msg::AllFiles(true)));
    assert!(stage.game.core.has_many_to_come());
    assert!(batch(&mut stage, &[]) > 500);
    assert!(!stage.game.core.has_many_to_come() && stage.game.core.all_files);
}

#[test]
fn the_zip_waits_for_every_file() {
    let mut stage = stage();
    edit(&mut stage, HEALTH, "\"xpos\"", "\"xpos\" // here\n");
    stage.send(Msg::Over(Over::Export));
    stage.press(&Msg::Export(export::Msg::Go));
    assert!(stage.html.contains("Building…") && stage.html.contains("role=\"progressbar\""));
    device(&mut stage, "export:progress", json!([400, 800]));
    assert!(stage.html.contains("width:50%"));
    // One is lost: there is no zip, and the next try asks for that one alone.
    let lost = "resource/ui/mainmenuoverride.res";
    batch(&mut stage, &[lost]);
    assert!(stage.html.contains("Could not build the zip.") && commands(&mut stage, "assets:give").is_empty());
    stage.press(&Msg::Export(export::Msg::Go));
    assert_eq!(batch(&mut stage, &[]), 1);
    assert_eq!(commands(&mut stage, "assets:give"), [json!("my_hud.zip")]);
    assert!(stage.html.contains("Downloaded my_hud.zip") && !stage.html.contains("aria-modal"));
    let zip = io::take("give").unwrap();
    let base = stage.game.core.index();
    let read = tf2_hud::zip::import(&zip, base, tf2_hud::zip::LIMITS).unwrap();
    assert_eq!((read.overlay.len(), read.root.as_str()), (1, "my_hud"));
    assert_eq!(read.unchanged, base.unwrap().in_order().iter().filter(|path| path.contains('/')).count() - 1);
    assert!(read.overlay.file(HEALTH).unwrap().as_text().unwrap().contains("// here"));
}

#[test]
fn a_zip_of_the_changes_asks_for_the_licence_alone() {
    let mut stage = stage();
    stage.send(Msg::Over(Over::Export));
    stage.send(Msg::Export(export::Msg::Whole(false)));
    assert!(!stage.presses().contains(&kit::act(&Msg::Export(export::Msg::Go))));
    edit(&mut stage, HEALTH, "\"xpos\"", "\"xpos\" // here\n");
    stage.press(&Msg::Export(export::Msg::Go));
    assert_eq!(batch(&mut stage, &[]), 1);
    let zip = io::take("give").unwrap();
    let zip = tf2_hud::zip::Zip::read(&zip).unwrap();
    let mut names: Vec<_> = zip.files.iter().map(|file| file.name.to_string()).collect();
    names.sort();
    let own = ["LICENSE", "README.txt", "info.vdf", HEALTH];
    assert_eq!(names, own.map(|name| format!("my_hud/{name}")));
}

#[test]
fn assets_are_drawn_played_replaced_and_registered() {
    let mut stage = stage();
    on(&mut stage, Tab::Assets);
    pick(&mut stage, "assets", &[("face.ttf", b"none"), ("tick.wav", b"wave"), ("dot.png", b"png")]);
    stage.press(&Msg::Assets(assets::Msg::Upload(assets::Up::Add)));
    let own = |msg| Msg::Assets(msg);

    // The file has no name in it, so the font has the file's.
    let font = "resource/face.ttf";
    stage.press(&own(assets::Msg::Font(font.into())));
    stage.wait(1.0);
    stage.send(own(assets::Msg::FontName("My Face".into())));
    stage.send(own(assets::Msg::Tall("999".into())));
    assert!(stage.html.contains("value=\"MyFace\"") && stage.html.contains("value=\"200\""));
    stage.press(&own(assets::Msg::Register));
    let scheme = stage.game.core.text("resource/clientscheme.res").unwrap();
    assert!(scheme.contains(font) && scheme.contains("MyFace"));
    assert!(stage.game.core.scheme().font_names.iter().any(|(_, name)| name == "MyFace"));

    stage.press(&own(assets::Msg::Sort(assets::Sort::Sounds)));
    let sound = "sound/ui/tick.wav";
    stage.press(&own(assets::Msg::Play(sound.into())));
    stage.wait(1.0);
    assert_eq!(commands(&mut stage, "assets:play"), [json!(sound)]);
    assert_eq!(io::take("play").as_deref(), Some(&b"wave"[..]));
    let plays = |stage: &Stage<Editor>| {
        stage.html.split('<').any(|tag| tag.contains("Play tick.wav") && tag.contains("aria-pressed=\"true\""))
    };
    assert!(plays(&stage));
    device(&mut stage, "assets:quiet", json!(sound));
    assert!(!plays(&stage));

    stage.press(&own(assets::Msg::Sort(assets::Sort::Textures)));
    let picture = "materials/vgui/custom/dot.png";
    let look = kit::act(&own(assets::Msg::Look(picture.into())));
    let wants = |stage: &Stage<Editor>| stage.html.contains(&look.replace('"', "&quot;"));
    for _ in 0..40 {
        if wants(&stage) {
            break;
        }
        stage.send(own(assets::Msg::More));
    }
    assert!(wants(&stage));
    stage.send(own(assets::Msg::Look(picture.into())));
    stage.wait(1.0);
    assert_eq!(commands(&mut stage, "assets:picture"), [json!([picture, null])]);
    device(&mut stage, "assets:picture", json!([picture, "blob:1"]));
    assert!(stage.html.contains("src=\"blob:1\"") && !wants(&stage));
    // Another file, another picture.
    stage.press(&own(assets::Msg::Replace(picture.into())));
    pick(&mut stage, "assets:replace", &[("new.png", b"other")]);
    assert_eq!(stage.game.core.bytes(picture).as_deref(), Some(&b"other"[..]));
    assert!(wants(&stage));
    stage.press(&own(assets::Msg::Delete(picture.into())));
    assert!(!stage.game.core.has(picture));
}

#[test]
fn a_texture_of_the_game_is_fetched_and_drawn() {
    let mut stage = stage();
    on(&mut stage, Tab::Assets);
    let core = &stage.game.core;
    let path = core.paths().into_iter().find(|path| path.ends_with(".vtf") && core.bytes(path).is_none()).unwrap();
    stage.send(Msg::Assets(assets::Msg::Look(path.to_string())));
    bring(&mut stage);
    stage.wait(1.0);
    let drawn = commands(&mut stage, "assets:picture");
    let size = |at: usize| drawn[0][1][at].as_u64().unwrap();
    assert_eq!(io::take(&format!("picture:{path}")).unwrap().len() as u64, size(0) * size(1) * 4);
}

#[test]
fn the_match_is_set() {
    use test::{Msg as Own, Of};
    let mut stage = stage();
    on(&mut stage, Tab::Test);
    let send = |stage: &mut Stage<Editor>, msg| stage.send(Msg::Test(msg));
    send(&mut stage, Own::Set(Of::Health, "12000".into()));
    assert_eq!(stage.game.core.state.health, 9999.0);
    send(&mut stage, Own::Set(Of::Health, String::new()));
    assert_eq!(stage.game.core.state.health, 9999.0);
    stage.send(Msg::Menu("test-class".into()));
    stage.press(&Msg::Test(Own::Class(tf2_hud::state::Class::Heavy)));
    let state = &stage.game.core.state;
    assert_eq!((state.health, state.max_health, state.weapon.as_str()), (300.0, 300.0, "auto"));
    assert!(stage.html.contains("Weapon: Minigun"));
    stage.press(&Msg::Test(Own::Preset(1)));
    assert_eq!(stage.game.core.state.health, 24.0);
    let event = tf2_hud::state::PLAY.events[0].id.0;
    send(&mut stage, Own::Event(event.into(), true));
    assert_eq!(stage.game.core.state.events, [event]);
    send(&mut stage, Own::Set(Of::Opacity, "40".into()));
    assert_eq!(stage.game.core.view.hud_opacity, 0.4);

    assert!(!stage.html.contains("Overlay screenshot"));
    device(&mut stage, "test:shot", json!("blob:shot"));
    assert!(stage.html.contains("Overlay screenshot") && stage.game.core.view.backdrop == Behind::Image);
    stage.press(&Msg::Test(Own::NoShot));
    assert_eq!(commands(&mut stage, "assets:forget"), [json!("blob:shot")]);
    assert!(stage.game.core.view.backdrop == Behind::Auto);
    stage.press(&Msg::Test(Own::Reset));
    assert_eq!(stage.game.core.state, tf2_hud::state::State::default());
}

#[test]
fn an_animation_runs_by_hand() {
    use test::Msg as Own;
    let mut stage = stage();
    on(&mut stage, Tab::Test);
    assert!(stage.html.contains("Loading the HUD’s animations…"));
    stage.send(Msg::Test(Own::Near));
    bring(&mut stage);
    assert!(stage.html.contains("Run an event from hudanimations"));
    stage.press(&Msg::Test(Own::List));
    assert!(stage.html.matches("role=\"option\"").count() == 61 && stage.html.contains("data-seen"));
    stage.send(Msg::Test(Own::Typed("hudhealthbonuspulse".into())));
    stage.send(Msg::Test(Own::First));
    assert!(stage.html.contains("Animation event: HudHealthBonusPulse"));
    stage.press(&Msg::Test(Own::Run));
    assert!(stage.game.core.moving());
    stage.press(&Msg::Test(Own::Still));
    assert!(!stage.game.core.moving());
}
