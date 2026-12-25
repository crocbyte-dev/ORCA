use super::*;
use tempfile::TempDir;

fn world() -> (TempDir, Places) {
    let t = TempDir::new().unwrap();
    let p = Places { claude: t.path().join("claude"), conf: t.path().join("conf") };
    std::fs::create_dir_all(p.skills()).unwrap();
    (t, p)
}

fn put(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn skill(p: &Places, name: &str) {
    put(&p.skills().join(name).join("SKILL.md"), &format!("---\nname: {name}\ndescription: Does {name}\n---\nHow to."));
}

fn settings(p: &Places) -> Value {
    read_json(&p.settings()).unwrap_or_default()
}

fn only(projects: &[&str], roles: &[&str]) -> Scope {
    Scope { projects: projects.iter().map(|s| s.to_string()).collect(), roles: roles.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

#[test]
fn headers_with_quotes_folded_text_and_lists() {
    let (h, body) = front("---\nname: \"My skill\"\ndescription: >\n  Two lines\n  of text: yes\ntools:\n  - Read\n  - Bash\n# note\n---\n\nBody\n---\nmore");
    assert_eq!(h["name"], "My skill");
    assert_eq!(h["description"], "Two lines of text: yes");
    assert_eq!(h["tools"], "Read, Bash");
    assert_eq!(body, "Body\n---\nmore");
    assert_eq!(front("no header").1, "no header");
    assert!(front("---\nname: x\nnever closed").0.is_empty());
    assert_eq!(front("---\r\nname: x\r\n---\r\nhi").0["name"], "x");
}

#[test]
fn names_that_work_on_both_systems() {
    for n in ["release-checklist", "a", "my_skill.v2"] {
        assert!(valid_name(n), "{n}");
    }
    for n in ["", ".hidden", "synced", "../x", "a/b", "a b", "con", "COM1", "lpt9.txt", "end.", "é"] {
        assert!(!valid_name(n), "{n}");
    }
}

#[test]
fn a_skill_can_be_everywhere_off_or_only_somewhere() {
    let (_t, p) = world();
    skill(&p, "a");
    std::fs::write(p.settings(), r#"{"theme":"dark","skillOverrides":{"mine":"off"},"model":"opus"}"#).unwrap();
    scope_in(&p, "a", Some(Scope { on: false, ..Default::default() })).unwrap();
    assert_eq!(settings(&p)["skillOverrides"], json!({ "mine": "off", "a": "off" }));
    scope_in(&p, "a", Some(only(&["p1"], &[]))).unwrap();
    assert_eq!(settings(&p)["skillOverrides"]["a"], "off", "off for everyone, on for that project's chats");
    scope_in(&p, "a", Some(Scope::default())).unwrap();
    let text = std::fs::read_to_string(p.settings()).unwrap();
    assert_eq!(settings(&p)["skillOverrides"], json!({ "mine": "off" }), "what others switched off stays");
    assert!(text.find("theme") < text.find("skillOverrides") && text.find("skillOverrides") < text.find("model"), "order kept: {text}");
    scope_in(&p, "a", Some(only(&["p1"], &[]))).unwrap();
    scope_in(&p, "a", None).unwrap();
    assert!(settings(&p)["skillOverrides"].get("a").is_none(), "deleted skills leave nothing behind");
    assert!(load_state(&p).skills.is_empty());
}

#[test]
fn a_broken_settings_file_is_not_touched() {
    let (_t, p) = world();
    std::fs::write(p.settings(), "{ oops").unwrap();
    assert!(scope_in(&p, "a", Some(Scope { on: false, ..Default::default() })).is_err());
    assert_eq!(std::fs::read_to_string(p.settings()).unwrap(), "{ oops");
    assert!(load_state(&p).skills.is_empty(), "and nothing is remembered as done");
}

#[test]
fn limited_skills_reach_only_their_project_or_role() {
    let mut s = State::default();
    s.skills.insert("proj".into(), only(&["p1"], &[]));
    s.skills.insert("role".into(), only(&[], &["p1/script"]));
    s.skills.insert("all".into(), Scope::default());
    s.skills.insert("off".into(), Scope { on: false, ..only(&["p1"], &[]) });
    s.skills.insert("other".into(), Scope { system: Some("plan9".into()), ..only(&["p1"], &[]) });
    assert_eq!(skills_for(&s, Some("p1"), Some("script")), ["proj", "role"]);
    assert_eq!(skills_for(&s, Some("p1"), Some("check")), ["proj"]);
    assert_eq!(skills_for(&s, Some("p1"), None), ["proj"]);
    assert!(skills_for(&s, Some("p2"), Some("script")).is_empty());
    assert!(skills_for(&s, None, None).is_empty());
}

#[test]
fn several_settings_become_one() {
    let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let out = join_settings(a(&["--resume", "x", "--settings", r#"{"hooks":{"a":1}}"#, "--name", "n"]), Some(json!({ "skillOverrides": { "s": "on" } })));
    assert_eq!(out[..4], a(&["--resume", "x", "--name", "n"])[..]);
    assert_eq!(serde_json::from_str::<Value>(&out[5]).unwrap(), json!({ "hooks": { "a": 1 }, "skillOverrides": { "s": "on" } }));
    assert_eq!(join_settings(a(&["-p"]), None), a(&["-p"]));
    assert_eq!(join_settings(a(&["--settings", "/a/file.json"]), None), a(&["--settings", "/a/file.json"]), "a file name is left alone");
}

#[test]
fn github_links() {
    let r = |o: &str, n: &str, a: &str, p: &str| Some(Repo { owner: o.into(), name: n.into(), at: a.into(), path: p.into() });
    assert_eq!(github("https://github.com/me/skills"), r("me", "skills", "HEAD", ""));
    assert_eq!(github("me/skills.git"), r("me", "skills", "HEAD", ""));
    assert_eq!(github("github.com/me/skills/tree/main/a/b/"), r("me", "skills", "main", "a/b"));
    assert_eq!(github("https://github.com/me/skills/blob/main/a/SKILL.md?plain=1"), r("me", "skills", "main", "a"));
    for bad in ["", "hello", "https://example.com/a/b", "https://github.com/me", "github.com/me/x/tree/main/../..", "github.com/me/x/issues/1", "a/b/c", "example.com/x", "https://github.com.evil.com/a/b"] {
        assert_eq!(github(bad), None, "{bad}");
    }
}

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, t) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(t.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn an_archive_only_writes_inside_its_folder() {
    let t = TempDir::new().unwrap();
    let to = t.path().join("in");
    std::fs::create_dir_all(&to).unwrap();
    unzip(zip_of(&[("repo-1/a/SKILL.md", "x"), ("repo-1/b/SKILL.md", "y"), ("../../evil.md", "z"), ("/abs.md", "z")]), &to, true, "a").unwrap();
    assert_eq!(walk(t.path()), [PathBuf::from("in/a/SKILL.md")]);
}

#[test]
fn finds_skills_and_agents_and_says_what_they_can_do() {
    let (t, p) = world();
    skill(&p, "tidy");
    let d = t.path().join("from");
    put(&d.join("skills/tidy/SKILL.md"), "---\nname: Tidy up\ndescription: Cleans\nallowed-tools: Bash(rm *)\n---\nNow: !`git status`\n");
    put(&d.join("skills/tidy/scripts/go"), "#!/bin/sh\n");
    put(&d.join("skills/tidy/examples/x/SKILL.md"), "---\nname: inner\n---\n");
    put(&d.join("agents/focus.md"), "---\nname: focus\ndescription: Short answers\ntools: Read, Grep\nmodel: haiku\n---\nBe brief.");
    put(&d.join("README.md"), "---\nname: readme\ndescription: not an agent\n---\n");
    let items = find_items(&d, "x", &p);
    assert_eq!(items.iter().map(|i| (i.kind, i.name.as_str())).collect::<Vec<_>>(), [("skill", "tidy"), ("agent", "focus")]);
    let s = &items[0];
    assert_eq!((s.title.as_str(), s.allowed.as_str(), s.exists), ("Tidy up", "Bash(rm *)", true));
    assert_eq!(s.programs, ["scripts/go"]);
    assert_eq!(s.runs, ["git status"]);
    assert_eq!((items[1].prompt.as_str(), items[1].tools.as_str(), items[1].model.as_str()), ("Be brief.", "Read, Grep", "haiku"));
}

#[test]
fn a_single_file_or_a_bare_skill_folder_works_too() {
    let (t, p) = world();
    put(&t.path().join("one/helper.md"), "---\nname: Focus Helper\ndescription: d\n---\nx");
    assert_eq!(find_items(&t.path().join("one"), "helper", &p)[0].name, "helper");
    put(&t.path().join("two/SKILL.md"), "---\nname: Bare\ndescription: d\n---\nx");
    assert_eq!(find_items(&t.path().join("two"), "my-skill", &p)[0].name, "my-skill");
}

#[test]
fn adding_replaces_and_keeps_the_old_one() {
    let (t, p) = world();
    skill(&p, "tidy");
    scope_in(&p, "tidy", Some(only(&["p1"], &[]))).unwrap();
    let w = t.path().join("wait");
    put(&w.join("tidy/SKILL.md"), "---\nname: tidy\ndescription: new\n---\n");
    put(&w.join("agents/f.md"), "---\nname: f\ndescription: d\n---\nx");
    let bin = |x: &Path| std::fs::rename(x, t.path().join("bin")).map_err(|e| e.to_string());
    for i in find_items(&w, "", &p) {
        add_in(&p, &w, &i, "https://github.com/me/x", bin).unwrap();
    }
    let k = list_in(&p);
    assert_eq!((k.skills.len(), k.skills[0].description.as_str(), k.agents[0].name.as_str()), (1, "new", "f"));
    assert_eq!(k.skills[0].scope, Scope { from: Some("https://github.com/me/x".into()), ..only(&["p1"], &[]) }, "still only there");
    assert!(t.path().join("bin/SKILL.md").exists());
}

#[test]
fn skills_in_a_crew_file_cannot_escape() {
    let t = TempDir::new().unwrap();
    let one = |name: &str, path: &str| BTreeMap::from([(name.to_owned(), vec![Packed { path: path.into(), data: "eA==".into() }])]);
    unpack(&one("ok", "a/b.txt"), t.path()).unwrap();
    assert!(t.path().join("ok/a/b.txt").exists());
    for (n, p) in [("ok", "../x"), ("ok", "/etc/x"), ("ok", "a\\..\\x"), ("ok", "C:x"), ("..", "x"), ("ok", "")] {
        assert!(unpack(&one(n, p), t.path()).is_err(), "{n} {p}");
    }
}

#[test]
fn listing_shows_synced_ones_apart_and_reads_foreign_switches() {
    let (_t, p) = world();
    skill(&p, "a");
    put(&p.skills().join("synced/acc/docx/SKILL.md"), "---\nname: docx\ndescription: Word\n---\n");
    std::fs::write(p.settings(), r#"{"skillOverrides":{"a":"off"}}"#).unwrap();
    let k = list_in(&p);
    assert_eq!((k.skills.len(), k.skills[0].scope.on, k.synced.len(), k.synced[0].title.as_str()), (1, false, 1, "docx"));
}

#[cfg(target_os = "linux")]
#[test]
fn trash_on_another_disk_gets_a_full_copy_first() {
    use std::os::unix::fs::MetadataExt;
    let shm = Path::new("/dev/shm");
    if !shm.is_dir() {
        return;
    }
    let from = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir_in(shm).unwrap();
    if from.path().metadata().unwrap().dev() == bin.path().metadata().unwrap().dev() {
        return; // one disk here: nothing to check
    }
    let skill = from.path().join("a");
    std::fs::create_dir_all(skill.join("sub")).unwrap();
    std::fs::write(skill.join("sub/x.txt"), "x").unwrap();
    std::os::unix::fs::symlink("sub/x.txt", skill.join("link")).unwrap();
    let to = crate::chats::move_to_trash(&skill, bin.path()).unwrap();
    assert!(!skill.exists());
    assert_eq!(std::fs::read_to_string(to.join("sub/x.txt")).unwrap(), "x");
    assert!(to.join("link").symlink_metadata().unwrap().file_type().is_symlink());
    assert!(bin.path().join("info/a.trashinfo").exists());
}
