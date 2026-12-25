//! Handoff notes along links, in temp project folders (registry redirected per test thread).

use super::*;
use crate::store::{self, Graph, TEST_REGISTRY};
use tempfile::TempDir;

struct Env {
    _tmp: TempDir,
    pid: String,
    root: String,
}

fn s(x: &str) -> String {
    x.to_owned()
}

/// Project with nodes dev, test, docs and links dev->test, test->dev.
fn setup() -> Env {
    let tmp = TempDir::new().unwrap();
    TEST_REGISTRY.with(|t| *t.borrow_mut() = Some(tmp.path().join("config/projects.json")));
    let root = tmp.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let p = store::add_project(root.to_string_lossy().into_owned(), None).unwrap();
    for l in ["Dev", "Test", "Docs"] {
        store::add_node(p.id.clone(), s(l), None).unwrap();
    }
    let g: Graph = serde_json::from_value(serde_json::json!({
        "positions": {},
        "links": [
            { "id": "dev->test", "from": "dev", "to": "test" },
            { "id": "test->dev", "from": "test", "to": "dev" }
        ]
    }))
    .unwrap();
    store::save_graph(p.id.clone(), g).unwrap();
    Env { _tmp: tmp, pid: p.id, root: root.to_string_lossy().into_owned() }
}

fn state(e: &Env, link: &str) -> LinkState {
    list_handoffs()
        .into_iter()
        .find(|p| p.project_id == e.pid)
        .unwrap()
        .links
        .into_iter()
        .find(|l| l.id == link)
        .expect("link listed")
}

#[test]
fn count_notes_by_headings() {
    assert_eq!(count_notes(""), 0);
    assert_eq!(count_notes("  \n"), 0);
    assert_eq!(count_notes("just text"), 1);
    assert_eq!(count_notes("## a\nx\n\n## b\ny"), 2);
    assert_eq!(count_notes("### not a note heading\ntext"), 1);
    // with "· from" headings, other "## " lines are part of a note
    assert_eq!(count_notes("## 2026-12-18 10:00 · from Product\n## Requirements\n- a\n## 2026-12-18 11:00 · from Product\nmore"), 2);
}

#[test]
fn links_start_empty() {
    let e = setup();
    let st = state(&e, "dev->test");
    assert_eq!((st.size, st.delivered, st.unread), (0, 0, 0));
    assert!(st.path.replace('\\', "/").ends_with(".sandbox/handoffs/dev__test.md"));
}

#[test]
fn append_creates_file_with_heading() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("  Built login page.\nPlease test it.  ")).unwrap();
    let text = std::fs::read_to_string(Path::new(&e.root).join(".sandbox/handoffs/dev__test.md")).unwrap();
    assert!(text.starts_with("## "));
    assert!(text.contains("· from Dev\n\nBuilt login page.\nPlease test it.\n"));
    assert_eq!(state(&e, "dev->test").unread, 1);
}

#[test]
fn notes_accumulate_and_stay_separate() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("one")).unwrap();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("two")).unwrap();
    let t = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    assert_eq!(t.read, "");
    assert_eq!(count_notes(&t.unread), 2);
    assert!(t.unread.contains("one\n\n## "), "blank line between notes");
    assert_eq!(state(&e, "dev->test").unread, 2);
}

#[test]
fn empty_note_is_rejected() {
    let e = setup();
    assert!(append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s(" \n ")).is_err());
}

#[test]
fn author_cannot_inject_extra_lines() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev\n## fake heading"), s("x")).unwrap();
    assert_eq!(state(&e, "dev->test").unread, 1);
}

#[test]
fn deliver_marks_read_and_new_notes_stay_unread() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("first")).unwrap();
    let t = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    // a new note arrives after reading but before marking
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("second")).unwrap();
    mark_delivered(e.pid.clone(), s("dev->test"), t.size).unwrap();

    let st = state(&e, "dev->test");
    assert_eq!(st.unread, 1, "the note that arrived in between is still unread");
    let t2 = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    assert!(t2.read.contains("first"));
    assert!(t2.unread.contains("second") && !t2.unread.contains("first"));
}

#[test]
fn links_are_independent() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("to test")).unwrap();
    assert_eq!(state(&e, "test->dev").unread, 0);
    let t = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    mark_delivered(e.pid.clone(), s("dev->test"), t.size).unwrap();
    append_handoff(e.pid.clone(), s("test->dev"), s("Test"), s("bug found")).unwrap();
    assert_eq!(state(&e, "dev->test").unread, 0);
    assert_eq!(state(&e, "test->dev").unread, 1);
}

#[test]
fn mark_beyond_size_is_clamped() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("x")).unwrap();
    mark_delivered(e.pid.clone(), s("dev->test"), 1_000_000).unwrap();
    let st = state(&e, "dev->test");
    assert_eq!(st.delivered, st.size);
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("y")).unwrap();
    assert_eq!(state(&e, "dev->test").unread, 1, "later notes still show up");
}

#[test]
fn file_shrunk_by_hand_does_not_break() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("a long first note ✓✓✓")).unwrap();
    let t = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    mark_delivered(e.pid.clone(), s("dev->test"), t.size).unwrap();
    let path = Path::new(&e.root).join(".sandbox/handoffs/dev__test.md");
    std::fs::write(&path, "## short ✓\n").unwrap(); // user cleaned the file up
    let st = state(&e, "dev->test");
    assert_eq!(st.delivered, st.size, "offset clamps to the new size");
    assert_eq!(st.unread, 0);
    read_handoff(e.pid.clone(), s("dev->test")).unwrap();
}

#[test]
fn offset_inside_a_multibyte_char_is_safe() {
    let e = setup();
    let path = Path::new(&e.root).join(".sandbox/handoffs/dev__test.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "## n ✓ done\nmore").unwrap();
    // "## n " is 5 bytes, then ✓ is 3 bytes: point into the middle of it
    mark_delivered(e.pid.clone(), s("dev->test"), 6).unwrap();
    let t = read_handoff(e.pid.clone(), s("dev->test")).unwrap();
    assert_eq!(format!("{}{}", t.read, t.unread), "## n ✓ done\nmore");
    state(&e, "dev->test"); // must not panic either
}

#[test]
fn notes_written_by_claude_directly_are_seen() {
    let e = setup();
    let path = handoff_path(e.pid.clone(), s("dev->test")).unwrap();
    assert!(Path::new(&path).exists(), "created empty so Claude can append");
    std::fs::write(&path, "## 2026-11-21 · from Dev\n\nRefactored store.rs\n").unwrap();
    assert_eq!(state(&e, "dev->test").unread, 1);
}

#[test]
fn unknown_link_is_rejected() {
    let e = setup();
    assert!(read_handoff(e.pid.clone(), s("dev->docs")).is_err());
    assert!(append_handoff(e.pid.clone(), s("x"), s("a"), s("b")).is_err());
    assert!(mark_delivered(e.pid.clone(), s("nope"), 0).is_err());
    assert!(handoff_path(e.pid.clone(), s("../../etc")).is_err());
}

#[test]
fn link_to_deleted_node_disappears_but_file_is_kept() {
    let e = setup();
    append_handoff(e.pid.clone(), s("dev->test"), s("Dev"), s("keep me")).unwrap();
    store::delete_node(e.pid.clone(), s("test")).unwrap();
    let links = list_handoffs().into_iter().find(|p| p.project_id == e.pid).unwrap().links;
    assert!(links.is_empty());
    assert!(Path::new(&e.root).join(".sandbox/handoffs/dev__test.md").exists(), "history kept");
}

#[test]
fn graph_link_to_missing_node_is_refused() {
    let e = setup();
    let g: Graph = serde_json::from_value(serde_json::json!({
        "links": [{ "id": "dev->ghost", "from": "dev", "to": "ghost" }]
    }))
    .unwrap();
    store::save_graph(e.pid.clone(), g).unwrap();
    assert!(handoff_path(e.pid.clone(), s("dev->ghost")).is_err());
}

#[test]
fn stamp_looks_like_a_utc_time() {
    let st = stamp();
    assert_eq!(st.len(), "2026-11-21 14:03 UTC".len(), "{st}");
    assert!(st.starts_with("20") && st.ends_with(" UTC"));
}

#[test]
fn stamp_dates_are_correct_incl_leap_days() {
    assert_eq!(stamp_at(0), "1970-01-01 00:00 UTC");
    assert_eq!(stamp_at(951782400), "2000-02-29 00:00 UTC");
    assert_eq!(stamp_at(1795200000), "2026-11-20 18:40 UTC");
    assert_eq!(stamp_at(4107542399), "2100-02-28 23:59 UTC");
}

#[test]
fn link_state_carries_the_auto_flag_from_the_graph() {
    let e = setup();
    assert!(!state(&e, "dev->test").auto);
    let g: Graph = serde_json::from_value(serde_json::json!({
        "links": [
            { "id": "dev->test", "from": "dev", "to": "test", "auto": true },
            { "id": "test->dev", "from": "test", "to": "dev" }
        ]
    }))
    .unwrap();
    store::save_graph(e.pid.clone(), g).unwrap();
    assert!(state(&e, "dev->test").auto, "auto-delivery reads this flag");
    assert!(!state(&e, "test->dev").auto);
}
