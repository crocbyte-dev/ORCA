//! Two systems (their ~/.claude and settings folders) and one shared folder.
use super::*;
use tempfile::TempDir;

struct World {
    t: TempDir,
    a: Places,
    b: Places,
    hub: PathBuf,
}

fn world() -> World {
    let t = TempDir::new().unwrap();
    let side = |n: &str| Places { claude: t.path().join(n).join("claude"), conf: t.path().join(n).join("conf") };
    let hub = t.path().join("hub");
    std::fs::create_dir_all(&hub).unwrap();
    World { a: side("a"), b: side("b"), hub, t }
}

impl World {
    fn go(&self, p: &Places) -> KitReport {
        let bin = self.t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        sync(p, &self.hub, true, &|x| std::fs::rename(x, bin.join(format!("{}", crate::store::now_ms() + std::fs::read_dir(&bin).unwrap().count() as u64))).map_err(|e| e.to_string())).unwrap()
    }
}

fn put(p: PathBuf, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// `text` written `secs` ago
fn put_old(p: PathBuf, text: &str, secs: u64) {
    put(p.clone(), text);
    std::fs::OpenOptions::new().append(true).open(p).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(secs)).unwrap();
}

fn read(p: PathBuf) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

#[test]
fn every_case() {
    let (x, y, z) = (Some("x"), Some("y"), Some("z"));
    assert_eq!(decide(x, x, None), Act::Nothing);
    assert_eq!(decide(x, None, None), Act::Send);
    assert_eq!(decide(None, x, None), Act::Receive);
    assert_eq!(decide(x, y, None), Act::Both);
    assert_eq!(decide(y, x, x), Act::Send);
    assert_eq!(decide(x, y, x), Act::Receive);
    assert_eq!(decide(None, x, x), Act::DeleteThere);
    assert_eq!(decide(x, None, x), Act::DeleteHere);
    assert_eq!(decide(y, z, x), Act::Both);
    assert_eq!(decide(y, None, x), Act::Send, "changed here, deleted there: kept");
    assert_eq!(decide(None, y, x), Act::Receive);
}

#[test]
fn everything_arrives_on_the_other_system() {
    let w = world();
    put(w.a.rules(), "- be short");
    put(w.a.skills().join("s/SKILL.md"), "skill");
    put(w.a.skills().join("s/lib/x.py"), "code");
    put(w.a.skills().join("synced/z/SKILL.md"), "from the account");
    put(w.a.agents().join("f.md"), "agent");
    put(w.a.conf.join("crews/c.json"), "{}");
    put(w.a.state(), r#"{"skills":{"s":{"on":false}}}"#);
    let r = w.go(&w.a);
    assert_eq!((r.sent, r.received, r.notes.len()), (5, 0, 0));
    let r = w.go(&w.b);
    assert_eq!((r.sent, r.received, r.notes.len()), (0, 5, 0));
    assert_eq!(read(w.b.rules()), "- be short");
    assert_eq!(read(w.b.skills().join("s/lib/x.py")), "code");
    assert!(!w.b.skills().join("synced").exists());
    assert_eq!(read_json::<serde_json::Value>(&w.b.claude.join("settings.json")).unwrap()["skillOverrides"]["s"], "off", "switched off there too");
    let r = w.go(&w.a);
    assert_eq!((r.sent, r.received), (0, 0), "quiet when nothing changed");
}

#[test]
fn changes_and_deletions_travel() {
    let w = world();
    put(w.a.skills().join("s/SKILL.md"), "1");
    put(w.a.skills().join("s/old.txt"), "1");
    put(w.a.agents().join("f.md"), "agent");
    w.go(&w.a);
    w.go(&w.b);
    put(w.b.skills().join("s/SKILL.md"), "two");
    std::fs::remove_file(w.b.skills().join("s/old.txt")).unwrap();
    std::fs::remove_file(w.b.agents().join("f.md")).unwrap();
    w.go(&w.b);
    w.go(&w.a);
    assert_eq!(read(w.a.skills().join("s/SKILL.md")), "two");
    assert!(!w.a.skills().join("s/old.txt").exists() && !w.a.agents().join("f.md").exists());
    assert_eq!(w.go(&w.b).received, 0);
    // the last skill can be deleted too
    std::fs::remove_dir_all(w.a.skills().join("s")).unwrap();
    w.go(&w.a);
    w.go(&w.b);
    assert!(!w.b.skills().join("s").exists());
}

#[test]
fn changed_on_both_the_newer_wins_and_the_other_is_kept() {
    let w = world();
    put(w.a.rules(), "same");
    put(w.a.skills().join("s/SKILL.md"), "same");
    w.go(&w.a);
    w.go(&w.b);
    put_old(w.a.rules(), "older", 500);
    put_old(w.a.skills().join("s/SKILL.md"), "older skill", 500);
    put(w.b.rules(), "newer");
    put(w.b.skills().join("s/SKILL.md"), "newer skill");
    w.go(&w.b);
    let r = w.go(&w.a);
    assert_eq!(r.notes.len(), 2, "{r:?}");
    assert_eq!((read(w.a.rules()), read(w.a.skills().join("s/SKILL.md"))), ("newer".into(), "newer skill".into()));
    let kept: Vec<String> = files(&w.hub.join("replaced/kit")).into_iter().map(read).collect();
    assert!(kept.contains(&"older".into()) && kept.contains(&"older skill".into()), "{kept:?}");
    assert_eq!(read(w.hub.join("kit/CLAUDE.md")), "newer");
}

#[test]
fn a_lost_side_is_filled_again_not_taken_as_deleted() {
    let w = world();
    for s in ["s", "t"] {
        put(w.a.skills().join(s).join("SKILL.md"), s);
    }
    w.go(&w.a);
    w.go(&w.b);
    std::fs::remove_dir_all(&w.b.claude).unwrap(); // Windows installed again
    w.go(&w.b);
    assert_eq!(read(w.b.skills().join("s/SKILL.md")), "s");
    std::fs::remove_dir_all(w.hub.join("kit")).unwrap(); // the shared folder was emptied
    w.go(&w.a);
    assert_eq!(read(w.hub.join("kit/skills/t/SKILL.md")), "t");
    assert!(w.a.skills().join("t").exists());
}

#[test]
fn a_skill_for_the_other_system_only_stays_there() {
    let w = world();
    let other = if cfg!(windows) { "linux" } else { "windows" };
    put(w.a.skills().join("s/SKILL.md"), "1");
    put(w.a.state(), &format!(r#"{{"skills":{{"s":{{"system":"{other}"}}}}}}"#));
    w.go(&w.a);
    w.go(&w.b);
    assert!(!w.b.skills().join("s").exists());
    assert!(w.hub.join("kit/skills/s").exists(), "and is not taken as deleted");
}

#[cfg(unix)]
#[test]
fn links_are_left_alone() {
    let w = world();
    put(w.t.path().join("mine/SKILL.md"), "mine");
    std::fs::create_dir_all(w.a.skills()).unwrap();
    std::os::unix::fs::symlink(w.t.path().join("mine"), w.a.skills().join("s")).unwrap();
    assert_eq!(w.go(&w.a).sent, 0);
    put(w.b.skills().join("s/SKILL.md"), "theirs");
    w.go(&w.b);
    w.go(&w.a);
    assert_eq!(read(w.a.skills().join("s/SKILL.md")), "mine");
}
