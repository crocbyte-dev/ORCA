//! Two fake systems (their `~/.claude/projects`) and one shared folder.

use super::*;
use tempfile::TempDir;

const A: &str = "11111111-2222-4333-8444-555555555555";
const B: &str = "99999999-2222-4333-8444-555555555555";

struct World {
    _t: TempDir,
    linux: PathBuf,
    windows: PathBuf,
    hub: PathBuf,
}

fn world() -> World {
    let t = TempDir::new().unwrap();
    let d = |n: &str| {
        let p = t.path().join(n);
        std::fs::create_dir_all(&p).unwrap();
        p
    };
    World { linux: d("linux"), windows: d("windows"), hub: d("hub"), _t: t }
}

fn line(s: &str) -> String {
    serde_json::json!({ "type": "user", "cwd": "/nowhere/app", "message": { "content": s } }).to_string() + "\n"
}
fn say(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    OpenOptions::new().create(true).append(true).open(p).unwrap().write_all(s.as_bytes()).unwrap();
}
fn go(projects: &Path, w: &World) -> Report {
    let r = sync_in(projects, &w.hub, &HashSet::new(), true);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    r
}
fn chat(projects: &Path, id: &str) -> PathBuf {
    crate::chats::find_transcript(projects, id).expect("chat is there")
}
fn text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn a_chat_goes_over_and_comes_back_longer() {
    let w = world();
    let l = w.linux.join(format!("-x/{A}.jsonl"));
    say(&l, &line("from linux"));
    assert_eq!(go(&w.linux, &w).sent, 1);
    assert_eq!(go(&w.windows, &w).received, 1);
    let win = chat(&w.windows, A);
    assert_eq!(text(&win), text(&l), "byte for byte");
    assert!(same(stat(&win).unwrap(), stat(&l).unwrap()), "keeps its date, so lists stay in order");

    say(&win, &line("from windows"));
    assert_eq!(go(&w.windows, &w).sent, 1);
    let r = go(&w.linux, &w);
    assert_eq!((r.received, r.shared), (1, 1));
    assert_eq!(text(&l), line("from linux") + &line("from windows"));
    let r = go(&w.linux, &w);
    assert_eq!((r.sent, r.received), (0, 0), "nothing left to do");
}

#[test]
fn continued_on_both_sides_is_a_conflict_and_nothing_is_lost() {
    let w = world();
    let l = w.linux.join(format!("-x/{A}.jsonl"));
    say(&l, &line("start"));
    go(&w.linux, &w);
    go(&w.windows, &w);
    let win = chat(&w.windows, A);
    say(&l, &line("only linux"));
    say(&win, &line("only windows"));
    go(&w.linux, &w);
    let before = text(&win);
    let r = go(&w.windows, &w);
    assert_eq!(r.conflicts, [A]);
    assert_eq!(text(&win), before);
    assert_eq!(text(&w.hub.join(format!("chats/{A}/transcript.jsonl"))), text(&l));

    // "mine": the old shared copy is kept aside and this one goes out
    set_aside(&w.hub, A, "replaced").unwrap();
    assert_eq!(go(&w.windows, &w).sent, 1);
    assert_eq!(std::fs::read_dir(w.hub.join("replaced")).unwrap().count(), 1);
    assert_eq!(go(&w.linux, &w).conflicts, [A], "the other system decides for itself");
}

#[test]
fn an_open_chat_is_sent_but_never_written_to() {
    let w = world();
    let l = w.linux.join(format!("-x/{A}.jsonl"));
    say(&l, &line("one"));
    go(&w.linux, &w);
    go(&w.windows, &w);
    say(&chat(&w.windows, A), &line("two"));
    go(&w.windows, &w);
    let busy: HashSet<String> = [A.to_string()].into();
    assert_eq!(sync_in(&w.linux, &w.hub, &busy, true).received, 0);
    assert_eq!(text(&l), line("one"));
    assert_eq!(sync_in(&w.linux, &w.hub, &HashSet::new(), false).received, 0, "quitting only sends");
    assert_eq!(go(&w.linux, &w).received, 1);
}

#[test]
fn half_written_lines_wait() {
    let w = world();
    let l = w.linux.join(format!("-x/{A}.jsonl"));
    say(&l, &(line("one") + "{\"half"));
    go(&w.linux, &w);
    let hub = w.hub.join(format!("chats/{A}/transcript.jsonl"));
    assert_eq!(text(&hub), line("one"));
    say(&l, "\":1}\n");
    // an interrupted copy left part of a line in the shared file: repaired, not a conflict
    say(&hub, "{\"ha");
    assert_eq!(go(&w.linux, &w).sent, 1);
    assert_eq!(text(&hub), text(&l));
}

#[test]
fn deleted_chats_stay_deleted() {
    let w = world();
    let l = w.linux.join(format!("-x/{A}.jsonl"));
    say(&l, &line("one"));
    go(&w.linux, &w);
    std::fs::remove_file(&l).unwrap();
    set_aside(&w.hub, A, "deleted").unwrap();
    go(&w.linux, &w);
    assert!(!l.exists());
    assert_eq!(go(&w.windows, &w).received, 0);
    assert!(w.hub.join(format!("deleted/{A}/transcript.jsonl")).exists(), "kept, just not shared");
    set_aside(&w.hub, B, "deleted").unwrap();
    assert!(w.hub.join(format!("deleted/{B}")).exists(), "also when it was never shared");
}

#[test]
fn names_and_subagents_travel_with_the_chat() {
    let w = world();
    say(&w.linux.join(format!("-x/{A}.jsonl")), &line("one"));
    let side = w.linux.join(format!("-x/{A}"));
    say(&side.join("custom-title.json"), r#"{"customTitle":"Old"}"#);
    say(&side.join("subagents/agent-1.jsonl"), &line("sub"));
    go(&w.linux, &w);
    go(&w.windows, &w);
    let there = chat(&w.windows, A).with_extension("");
    assert_eq!(text(&there.join("subagents/agent-1.jsonl")), line("sub"));
    let title = there.join("custom-title.json");
    std::fs::write(&title, r#"{"customTitle":"New"}"#).unwrap();
    set_time(&title, SystemTime::now() + std::time::Duration::from_secs(10));
    go(&w.windows, &w);
    go(&w.linux, &w);
    assert!(text(&side.join("custom-title.json")).contains("New"), "the later name wins");
}

#[test]
fn files_that_are_not_chats_are_ignored() {
    let w = world();
    say(&w.linux.join("-x/notes.jsonl"), "x\n");
    std::fs::create_dir_all(w.hub.join("chats/..odd")).unwrap();
    assert_eq!(go(&w.linux, &w).shared, 0);
}

#[test]
fn picking_the_drive_or_the_folder_ends_in_the_same_place() {
    let t = TempDir::new().unwrap();
    let hub = hub_in(t.path());
    assert_eq!(hub, t.path().join("Yeacrew-chats"));
    assert_eq!(hub_in(&hub), hub);
    let old = t.path().join("ORCA-chats"); // from before the new name
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("machines.json"), "{}").unwrap();
    assert_eq!(hub_in(t.path()), old);
}

/// Your real chats -> shared folder -> an empty "other system". Reads the originals only.
/// `YEACREW_SHARE_TMP=<empty folder> cargo test real_chats -- --ignored --nocapture`
#[test]
#[ignore]
fn real_chats_survive_the_round_trip() {
    let tmp = PathBuf::from(std::env::var("YEACREW_SHARE_TMP").expect("YEACREW_SHARE_TMP"));
    let (hub, other) = (tmp.join("hub"), tmp.join("other"));
    std::fs::create_dir_all(&hub).unwrap();
    let real = crate::chats::projects_root().unwrap();
    let t = std::time::Instant::now();
    let r = sync_in(&real, &hub, &HashSet::new(), false);
    println!("send: {r:?} in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let r = sync_in(&other, &hub, &HashSet::new(), true);
    println!("receive: {} errors {:?} in {:?}", r.received, r.errors, t.elapsed());
    let t = std::time::Instant::now();
    let again = sync_in(&other, &hub, &HashSet::new(), true);
    println!("again: sent {} received {} in {:?}", again.sent, again.received, t.elapsed());
    assert!(r.errors.is_empty() && r.conflicts.is_empty() && again.received == 0 && again.sent == 0);
    for d in std::fs::read_dir(hub.join("chats")).unwrap().flatten() {
        let id = d.file_name().to_string_lossy().into_owned();
        let (a, b) = (chat(&real, &id), chat(&other, &id));
        let n = stat(&b).unwrap().0;
        assert!(n > 0 && same_start(&a, &b, n).unwrap(), "{id}");
    }
}
