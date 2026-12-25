//! Chat preview + full-text search on fake transcripts in a temp folder.

use super::*;
use tempfile::TempDir;

fn user(text: &str, ts: &str) -> String {
    serde_json::json!({ "type": "user", "timestamp": ts, "message": { "role": "user", "content": text } }).to_string()
}

fn said(blocks: serde_json::Value, ts: &str) -> String {
    serde_json::json!({ "type": "assistant", "timestamp": ts, "message": { "role": "assistant", "content": blocks } }).to_string()
}

fn text(t: &str) -> serde_json::Value {
    serde_json::json!([{ "type": "text", "text": t }])
}

const ID_A: &str = "aaaaaaaa-1111-2222-3333-444444444444";
const ID_B: &str = "bbbbbbbb-1111-2222-3333-444444444444";

fn setup(files: &[(&str, &str, Vec<String>)]) -> TempDir {
    let tmp = TempDir::new().unwrap();
    for (folder, id, lines) in files {
        let d = tmp.path().join(folder);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{id}.jsonl")), lines.join("\n") + "\n").unwrap();
    }
    tmp
}

#[test]
fn ids_must_look_like_uuids() {
    assert!(valid_id(ID_A));
    assert!(!valid_id("../../etc/passwd"));
    assert!(!valid_id("short"));
    assert!(!valid_id("aaaaaaaa-1111-2222-3333-44444444444g"));
}

#[test]
fn finds_transcript_in_any_project_folder() {
    let tmp = setup(&[("-home-u", ID_A, vec![user("hi", "t")]), ("-blaze-x", ID_B, vec![user("yo", "t")])]);
    assert!(find_transcript(tmp.path(), ID_B).unwrap().ends_with(format!("-blaze-x/{ID_B}.jsonl")));
    assert!(find_transcript(tmp.path(), "cccccccc-1111-2222-3333-444444444444").is_none());
}

#[test]
fn preview_shows_prompts_replies_and_tool_calls_in_order() {
    let lines = vec![
        serde_json::json!({ "type": "user", "isMeta": true, "message": { "content": "caveat" } }).to_string(),
        user("<command-name>/clear</command-name>", "t0"),
        user("fix the usb hang", "t1"),
        said(serde_json::json!([{ "type": "thinking", "thinking": "hmm" }, { "type": "text", "text": "Looking." },
            { "type": "tool_use", "name": "Bash", "input": { "command": "cargo test\nsecond line" } }]), "t2"),
        serde_json::json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "ok" }] } }).to_string(),
        said(serde_json::json!([{ "type": "tool_use", "name": "Edit", "input": { "file_path": "src/net.rs" } }]), "t3"),
        said(text("Fixed: added a timeout."), "t4"),
    ];
    let tmp = setup(&[("-home-u", ID_A, lines)]);
    let p = preview_file(&find_transcript(tmp.path(), ID_A).unwrap(), 50, 1500).unwrap();
    let got: Vec<(&str, &str)> = p.iter().map(|m| (m.role, m.text.as_str())).collect();
    assert_eq!(got, [
        ("user", "fix the usb hang"),
        ("assistant", "Looking."),
        ("tool", "Bash: cargo test"),
        ("tool", "Edit: src/net.rs"),
        ("assistant", "Fixed: added a timeout."),
    ]);
    assert_eq!(p[0].ts.as_deref(), Some("t1"));
}

#[test]
fn preview_limit_keeps_the_newest() {
    let lines: Vec<String> = (0..30).map(|i| user(&format!("msg {i}"), "t")).collect();
    let tmp = setup(&[("-home-u", ID_A, lines)]);
    let p = preview_file(&find_transcript(tmp.path(), ID_A).unwrap(), 3, 1500).unwrap();
    assert_eq!(p.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["msg 27", "msg 28", "msg 29"]);
}

#[test]
fn preview_of_big_file_reads_only_the_end_correctly() {
    // ~6 MB of filler before the last messages, forcing the backwards chunked read
    let filler = said(text(&"x".repeat(3000)), "t");
    let mut lines = vec![user("very first", "t")];
    lines.extend(std::iter::repeat(filler).take(2000));
    lines.push(user("near the end", "t"));
    lines.push(said(text("last reply"), "t"));
    let tmp = setup(&[("-home-u", ID_A, lines)]);
    let path = find_transcript(tmp.path(), ID_A).unwrap();
    let t = std::time::Instant::now();
    let p = preview_file(&path, 2, 1500).unwrap();
    assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
    assert_eq!(p.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["near the end", "last reply"]);
    // asking for more than the tail holds walks back to the very first message
    let all = preview_file(&path, 5000, 10).unwrap();
    assert_eq!(all[0].text, "very first");
    assert!(all[1].text.ends_with('…') && all[1].text.chars().count() == 11, "long text is cut");
}

#[test]
fn preview_skips_subagent_lines() {
    let mut side: serde_json::Value = serde_json::from_str(&said(text("subagent chatter"), "t")).unwrap();
    side["isSidechain"] = serde_json::json!(true);
    let tmp = setup(&[("-home-u", ID_A, vec![side.to_string(), said(text("main reply"), "t")])]);
    let p = preview_file(&find_transcript(tmp.path(), ID_A).unwrap(), 10, 1500).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].text, "main reply");
}

#[test]
fn search_finds_words_case_insensitively_with_snippets() {
    let tmp = setup(&[
        ("-home-u", ID_A, vec![user("The USB mode switch hangs", "t1"), said(text("The usb connect had no timeout."), "t2"), user("thanks", "t3")]),
        ("-home-u", ID_B, vec![user("unrelated chat", "t1")]),
    ]);
    let r = search_in(tmp.path(), "usb", 10);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].session_id, ID_A);
    assert_eq!(r[0].count, 2);
    let h = &r[0].hits[0];
    let marked: String = h.snippet.chars().skip(h.at[0]).take(h.at[1] - h.at[0]).collect();
    assert_eq!(marked, "USB", "match position points at the original text");
    assert_eq!(h.role, "user");
}

#[test]
fn search_ignores_tool_output_thinking_and_too_short_queries() {
    let tmp = setup(&[("-home-u", ID_A, vec![
        said(serde_json::json!([{ "type": "thinking", "thinking": "secret banana" }]), "t"),
        serde_json::json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "banana in output" }] } }).to_string(),
        said(serde_json::json!([{ "type": "tool_use", "name": "Bash", "input": { "command": "echo banana" } }]), "t"),
    ])]);
    assert!(search_in(tmp.path(), "banana", 10).is_empty());
    assert!(search_in(tmp.path(), "a", 10).is_empty());
    assert!(search_in(tmp.path(), "  ", 10).is_empty());
}

#[test]
fn search_ranks_by_number_of_matching_messages() {
    let tmp = setup(&[
        ("-home-u", ID_A, vec![user("zonedim once", "t")]),
        ("-home-u", ID_B, vec![user("zonedim one", "t"), user("zonedim two", "t"), user("zonedim three", "t"), user("zonedim four", "t")]),
    ]);
    let r = search_in(tmp.path(), "zonedim", 10);
    assert_eq!(r.iter().map(|c| c.session_id.as_str()).collect::<Vec<_>>(), [ID_B, ID_A]);
    assert_eq!(r[0].hits.len(), 3, "at most 3 snippets per chat");
    assert_eq!(r[0].count, 4);
    assert_eq!(hits_by_session(&r)[ID_B], 4);
}

#[test]
fn search_handles_unicode_text_around_matches() {
    let tmp = setup(&[("-home-u", ID_A, vec![user("Ąžuolas ✓ uses the crozlink tablet 🙂 daily", "t")])]);
    let r = search_in(tmp.path(), "crozlink", 10);
    let h = &r[0].hits[0];
    let marked: String = h.snippet.chars().skip(h.at[0]).take(h.at[1] - h.at[0]).collect();
    assert_eq!(marked, "crozlink");
}

#[test]
#[ignore]
fn time_real_search_and_preview() {
    let root = dirs::home_dir().unwrap().join(".claude/projects");
    for q in ["crozlink", "usb hang", "budget"] {
        let t = std::time::Instant::now();
        let r = search_in(&root, q, 60);
        println!("search {q:?}: {} chats, {:?}", r.len(), t.elapsed());
    }
    let biggest = std::fs::read_dir(root.join("-home-u")).unwrap().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .max_by_key(|e| e.metadata().unwrap().len()).unwrap().path();
    let t = std::time::Instant::now();
    let p = preview_file(&biggest, 14, 1500).unwrap();
    println!("preview of {} MB: {} msgs, {:?}", std::fs::metadata(&biggest).unwrap().len() / 1_000_000, p.len(), t.elapsed());
}

// ---------- delete to Trash ----------

/// A fake ~/.claude with one chat that has every kind of per-chat data.
fn claude_with_chat(id: &str) -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let claude = tmp.path().join(".claude");
    let proj = claude.join("projects/-home-u");
    std::fs::create_dir_all(proj.join(id).join("subagents")).unwrap();
    std::fs::write(proj.join(format!("{id}.jsonl")), user("hello", "t") + "\n").unwrap();
    std::fs::write(proj.join(id).join("subagents/agent-1.jsonl"), "x").unwrap();
    std::fs::create_dir_all(claude.join("file-history").join(id)).unwrap();
    std::fs::create_dir_all(claude.join("session-env").join(id)).unwrap();
    let trash = tmp.path().join("Trash");
    (tmp, claude, trash)
}

#[test]
fn delete_moves_everything_of_the_chat_to_trash_with_restore_info() {
    let (_tmp, claude, trash) = claude_with_chat(ID_A);
    // another chat must stay untouched
    std::fs::write(claude.join(format!("projects/-home-u/{ID_B}.jsonl")), "keep").unwrap();
    let n = delete_chat_in(&claude, &trash, ID_A, false).unwrap();
    assert_eq!(n, 4, "transcript, its folder, file-history, session-env");
    assert!(find_transcript(&claude.join("projects"), ID_A).is_none(), "gone from Claude Code");
    assert!(!claude.join("file-history").join(ID_A).exists());
    assert!(claude.join(format!("projects/-home-u/{ID_B}.jsonl")).exists());
    assert!(trash.join(format!("files/{ID_A}.jsonl")).exists(), "recoverable from Trash");
    assert!(trash.join(format!("files/{ID_A}/subagents/agent-1.jsonl")).exists());
    let info = std::fs::read_to_string(trash.join(format!("info/{ID_A}.jsonl.trashinfo"))).unwrap();
    // this Trash format is only used on Linux; Windows has its Recycle Bin
    if cfg!(unix) {
        assert!(info.starts_with("[Trash Info]\nPath=/"));
        assert!(info.contains(&format!("/.claude/projects/-home-u/{ID_A}.jsonl\n")));
    }
    assert!(info.contains("DeletionDate=20"));
}

#[test]
fn running_chat_is_never_deleted() {
    let (_tmp, claude, trash) = claude_with_chat(ID_A);
    assert!(delete_chat_in(&claude, &trash, ID_A, true).unwrap_err().contains("running"));
    assert!(find_transcript(&claude.join("projects"), ID_A).is_some());
    assert!(!trash.exists());
}

#[test]
fn delete_refuses_bad_ids_and_missing_chats() {
    let (_tmp, claude, trash) = claude_with_chat(ID_A);
    assert!(delete_chat_in(&claude, &trash, "../../etc", false).is_err());
    assert!(delete_chat_in(&claude, &trash, ID_B, false).unwrap_err().contains("not found"));
}

#[test]
fn same_name_in_trash_gets_a_new_name() {
    let (_tmp, claude, trash) = claude_with_chat(ID_A);
    std::fs::create_dir_all(trash.join("files")).unwrap();
    std::fs::write(trash.join(format!("files/{ID_A}.jsonl")), "older deleted copy").unwrap();
    delete_chat_in(&claude, &trash, ID_A, false).unwrap();
    assert_eq!(std::fs::read_to_string(trash.join(format!("files/{ID_A}.jsonl"))).unwrap(), "older deleted copy");
    assert!(trash.join(format!("files/{ID_A}.jsonl.2")).exists());
    assert!(trash.join(format!("info/{ID_A}.jsonl.2.trashinfo")).exists());
}

#[test]
fn trashinfo_paths_are_percent_encoded() {
    assert_eq!(percent_encode_path(Path::new("/home/u/a b/ž.txt")), "/home/u/a%20b/%C5%BE.txt");
}

#[test]
#[ignore]
fn preview_every_real_chat() {
    let root = dirs::home_dir().unwrap().join(".claude/projects");
    let mut bad = 0;
    for dir in std::fs::read_dir(&root).unwrap().flatten() {
        for f in std::fs::read_dir(dir.path()).unwrap().flatten() {
            let p = f.path();
            if p.extension().is_none_or(|x| x != "jsonl") { continue; }
            let id = p.file_stem().unwrap().to_string_lossy().into_owned();
            let found = find_transcript(&root, &id).is_some();
            let r = preview_file(&p, 30, 1500);
            let n = r.as_ref().map(|m| m.len()).unwrap_or(0);
            let size = f.metadata().unwrap().len();
            if !found || r.is_err() || n == 0 {
                bad += 1;
                println!("PROBLEM {id} valid_id={} found={found} err={:?} msgs={n} size={size}", valid_id(&id), r.err());
            }
        }
    }
    println!("problems: {bad}");
}

#[test]
fn rename_writes_the_title_file_and_only_touches_a_stopped_transcript() {
    let tmp = tempfile::TempDir::new().unwrap();
    let id = "aaaaaaaa-1111-2222-3333-444444444444";
    let dir = tmp.path().join("-home-u");
    std::fs::create_dir_all(dir.join(id)).unwrap();
    let file = dir.join(format!("{id}.jsonl"));
    std::fs::write(&file, "{\"type\":\"user\"}\n").unwrap();
    std::fs::write(dir.join(id).join("custom-title.json"), r#"{"customTitle":"old","keep":1}"#).unwrap();

    rename_chat_in(tmp.path(), id, "  New \n name ", true).unwrap();
    let side = std::fs::read_to_string(dir.join(id).join("custom-title.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&side).unwrap();
    assert_eq!((v["customTitle"].as_str(), v["keep"].as_i64()), (Some("New name"), Some(1)));
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 1, "a running transcript is left alone");

    rename_chat_in(tmp.path(), id, "Again", false).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.ends_with('\n') && text.lines().last().unwrap().contains(r#""customTitle":"Again""#));
    assert!(rename_chat_in(tmp.path(), id, "   ", false).is_err());
    assert!(rename_chat_in(tmp.path(), "bbbbbbbb-0000", "x", false).is_err());
}
