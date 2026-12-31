//! `console-core.test.ts`, the main cases.

use source_console::core::{Commands, Console, Level};
use source_console::cvar::{self, ConVar, Def, Type};
use source_console::files::{Files, NoStorage, Storage, cfg_name};
use source_console::tokenize::{MAX_ARGC, MAX_LENGTH, split_commands, tokenize, unquote};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Memory(Rc<RefCell<HashMap<String, String>>>);

impl Storage for Memory {
    fn get(&self, key: &str) -> Option<String> {
        self.0.borrow().get(key).cloned()
    }
    fn set(&mut self, key: &str, value: &str) -> bool {
        self.0.borrow_mut().insert(key.into(), value.into());
        true
    }
    fn remove(&mut self, key: &str) {
        self.0.borrow_mut().remove(key);
    }
}

fn console() -> Console {
    Console::new(Files::new("tf2", Box::new(Memory::default())))
}

fn texts(c: &Console) -> Vec<&str> {
    c.lines().iter().map(|l| l.text.as_str()).collect()
}

fn def(name: &str, default: &str, flags: u32) -> Def {
    Def { name: name.into(), kind: Type::Int, default: default.into(), flags, ..Def::default() }
}

#[test]
fn splits_and_tokenizes_as_the_engine() {
    assert_eq!(split_commands("echo a; echo b\necho c"), ["echo a", " echo b", "echo c"]);
    assert_eq!(split_commands("echo \"http://x\"; echo y // z; w"), ["echo \"http://x\"", " echo y "]);
    assert_eq!(split_commands("echo \"a\nb\""), ["echo \"a", "b\""]);
    let argv = |s: &str| tokenize(s).unwrap().argv;
    assert_eq!(argv("echo don't"), ["echo", "don", "'", "t"]);
    assert_eq!(argv("connect 1.2.3.4:27015"), ["connect", "1.2.3.4", ":", "27015"]);
    assert_eq!(argv("echo \"\" \"abc def"), ["echo", "", "abc def"]);
    let t = tokenize("say  \"hi there\" all").unwrap();
    assert_eq!(t.arg_s, "\"hi there\" all");
    assert_eq!(unquote("\"hi there\""), "hi there");
    assert_eq!(tokenize(&format!("echo {}", "x".repeat(MAX_LENGTH))), None);
    let many = tokenize(&format!("a {}", "b ".repeat(100))).unwrap();
    assert!(many.clamped && many.argv.len() == MAX_ARGC);
}

#[test]
fn variables_parse_clamp_and_refuse() {
    let mut i = ConVar::new(Def { min: Some(0.0), max: Some(10.0), ..def("i", "3", 0) });
    for (raw, held) in [("7.9", "7"), ("99", "10"), ("abc", "0")] {
        i.set(raw).unwrap();
        assert_eq!(i.string(), held);
    }
    let mut c = console();
    c.register_cvar(def("rep", "0", cvar::REPLICATED));
    c.register_cvar(def("cheaty", "0", cvar::CHEAT));
    c.submit(&mut (), "rep 1; cheaty 1");
    assert_eq!((c.cvar("rep").unwrap().int(), c.cvar("cheaty").unwrap().int()), (0, 0));
    let last = "Can't use cheat cvar cheaty in multiplayer, unless the server has sv_cheats set to 1.";
    assert_eq!(texts(&c).last(), Some(&last));
}

#[test]
fn server_variables_are_forwarded() {
    struct Sent(Vec<(String, Option<String>)>);
    impl Commands for Sent {
        fn forwards(&self) -> bool {
            true
        }
        fn forward(&mut self, _: &mut Console, name: &str, value: Option<&str>) {
            self.0.push((name.into(), value.map(str::to_owned)));
        }
    }
    let (mut c, mut sent) = (console(), Sent(Vec::new()));
    c.register_cvar(def("sv_cheats", "0", cvar::GAMEDLL | cvar::REPLICATED));
    c.submit(&mut sent, "sv_cheats 1; sv_cheats");
    assert_eq!(sent.0, [("sv_cheats".into(), Some("1".into())), ("sv_cheats".into(), None)]);
    assert_eq!(c.cvar("sv_cheats").unwrap().int(), 0);
}

#[test]
fn the_buffer_waits_and_stops_runaway_aliases() {
    let mut c = console();
    c.submit(&mut (), "echo a; wait; echo b; wait 2; echo c; nonsense");
    let said = |c: &Console| texts(c).into_iter().filter(|t| t.len() == 1).collect::<String>();
    assert_eq!(said(&c), "a");
    c.frame(&mut ());
    assert_eq!(said(&c), "ab");
    c.frame(&mut ());
    c.frame(&mut ());
    assert_eq!(said(&c), "abc");
    c.clear();
    c.submit(&mut (), "alias loop \"echo x; loop\"; loop");
    assert!(texts(&c).last().unwrap().contains("nests deeper than 32"));
    c.submit(&mut (), "alias a \"b;b\"; alias b \"a;a\"; a");
    assert!(
        c.lines().iter().any(|l| l.level == Level::Error && l.text.contains("overflow") || l.text.contains("nests"))
    );
    c.submit(&mut (), "alias tick \"echo t; wait; tick\"; tick");
    c.frame(&mut ());
    assert!(c.pending() > 0);
    c.submit(&mut (), "alias echo \"clear\"");
    assert!(texts(&c).last().unwrap().starts_with("Cannot alias"));
}

#[test]
fn toggle_and_increment() {
    let mut c = console();
    c.register_cvar(def("v", "0", 0));
    for (line, held) in [("toggle v", 1), ("toggle v", 0), ("toggle v 2 4 8; toggle v 2 4 8", 4)] {
        c.submit(&mut (), line);
        assert_eq!(c.cvar("v").unwrap().int(), held);
    }
    c.submit(&mut (), "incrementvar v 0 5 2");
    assert_eq!(c.cvar("v").unwrap().int(), 0);
    c.submit(&mut (), "incrementvar v 0 5 -1");
    assert_eq!(c.cvar("v").unwrap().int(), 5);
}

#[test]
fn cfgs_history_and_storage() {
    let memory = Memory::default();
    let mut c = Console::new(Files::new("tf2", Box::new(memory.clone())));
    c.files.write("autoexec.cfg", "echo auto\nexec other\nexec self");
    c.files.write("other", "echo other");
    c.files.write("self.cfg", "exec self");
    c.submit(&mut (), "exec autoexec; exec missing");
    let out = texts(&c);
    for line in ["auto", "other", "exec: couldn't exec missing"] {
        assert!(out.contains(&line), "{line}");
    }
    assert!(out.iter().any(|t| t.contains("nests too deep")));
    c.register_cvar(Def { flags: cvar::ARCHIVE, ..def("kept", "1", 0) });
    c.submit(&mut (), "kept 2; host_writeconfig");
    assert!(c.files.read("config.cfg").unwrap().contains("kept 2\n"));
    c.submit(&mut (), "echo 1");
    c.submit(&mut (), "echo 2");
    c.submit(&mut (), "echo 1");
    let again = Console::new(Files::new("tf2", Box::new(memory)));
    assert_eq!(again.history()[again.history().len() - 2..], ["echo 2", "echo 1"]);
    let mut none = Console::new(Files::new("tf2", Box::new(NoStorage)));
    none.submit(&mut (), "echo works; host_writeconfig");
    assert!(texts(&none).contains(&"works"));
    assert_eq!(cfg_name("cfg/Foo"), Some("foo.cfg".into()));
    assert_eq!((cfg_name("../x"), cfg_name("a/b/c"), cfg_name("a b")), (None, None, None));
}

#[test]
fn completes_names_then_values() {
    let mut c = console();
    c.register_cvar(Def { kind: Type::Bool, ..def("net_on", "0", 0) });
    assert_eq!(c.complete(&mut (), "echo a; net_", 8).items, ["net_on"]);
    let values = c.complete(&mut (), "net_on ", 8);
    assert_eq!((values.start, values.items), (0, vec!["net_on 0".to_owned(), "net_on 1".to_owned()]));
}
