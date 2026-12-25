//! History scanner against fake transcripts in a temp `projects/` folder,
//! written in the same line format Claude Code uses.

use super::*;
use std::io::Write;
use tempfile::TempDir;

fn user(text: &str) -> String {
    serde_json::json!({
        "type": "user", "cwd": "/home/u/proj", "timestamp": "2026-11-01T10:00:00Z",
        "message": { "role": "user", "content": text }
    })
    .to_string()
}

fn user_blocks(blocks: serde_json::Value) -> String {
    serde_json::json!({ "type": "user", "message": { "role": "user", "content": blocks } }).to_string()
}

fn assistant(text: &str) -> String {
    serde_json::json!({
        "type": "assistant", "timestamp": "2026-11-01T10:00:05Z",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }],
                     "usage": { "input_tokens": 5, "output_tokens": 7 } }
    })
    .to_string()
}

fn custom_title(t: &str) -> String {
    format!(r#"{{"type":"custom-title","customTitle":"{t}","sessionId":"x"}}"#)
}

fn ai_title(t: &str) -> String {
    format!(r#"{{"type":"ai-title","aiTitle":"{t}","sessionId":"x"}}"#)
}

struct Fixture {
    _tmp: TempDir,
    root: PathBuf,
    cache: Cache,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("projects");
        std::fs::create_dir_all(root.join("-home-u")).unwrap();
        Fixture { _tmp: tmp, root, cache: Cache::default() }
    }

    fn path(&self, id: &str) -> PathBuf {
        self.root.join("-home-u").join(format!("{id}.jsonl"))
    }

    fn write(&self, id: &str, lines: &[String]) {
        let mut text = lines.join("\n");
        text.push('\n');
        std::fs::write(self.path(id), text).unwrap();
    }

    fn append_raw(&self, id: &str, raw: &str) {
        let mut f = std::fs::OpenOptions::new().append(true).open(self.path(id)).unwrap();
        f.write_all(raw.as_bytes()).unwrap();
    }

    fn scan(&self) -> Vec<SessionInfo> {
        scan_root(&self.cache, &self.root)
    }

    fn get(&self, id: &str) -> SessionInfo {
        self.scan().into_iter().find(|s| s.id == id).expect("session listed")
    }
}

// ---------- titles ----------

#[test]
fn title_falls_back_to_first_prompt() {
    let f = Fixture::new();
    f.write("a", &[user("fix the login bug please"), assistant("ok"), user("second")]);
    let s = f.get("a");
    assert_eq!((s.title.as_str(), s.title_source), ("fix the login bug please", "prompt"));
}

#[test]
fn ai_title_beats_prompt_and_latest_wins() {
    let f = Fixture::new();
    f.write("a", &[user("hello"), ai_title("First guess"), ai_title("Better title")]);
    let s = f.get("a");
    assert_eq!((s.title.as_str(), s.title_source), ("Better title", "ai"));
}

#[test]
fn custom_title_beats_ai_title() {
    let f = Fixture::new();
    f.write("a", &[user("hello"), ai_title("Auto"), custom_title("brainroot dev")]);
    assert_eq!(f.get("a").title, "brainroot dev");
    assert_eq!(f.get("a").title_source, "custom");
}

#[test]
fn sidecar_title_file_wins() {
    let f = Fixture::new();
    f.write("a", &[user("hello"), custom_title("old name")]);
    let dir = f.root.join("-home-u/a");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("custom-title.json"), r#"{"customTitle":"renamed later"}"#).unwrap();
    assert_eq!(f.get("a").title, "renamed later");
}

#[test]
fn blank_sidecar_title_is_ignored() {
    let f = Fixture::new();
    f.write("a", &[ai_title("Auto")]);
    let dir = f.root.join("-home-u/a");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("custom-title.json"), r#"{"customTitle":"  "}"#).unwrap();
    assert_eq!(f.get("a").title, "Auto");
}

#[test]
fn empty_session_gets_placeholder() {
    let f = Fixture::new();
    f.write("a", &[r#"{"type":"mode","mode":"default"}"#.to_owned()]);
    let s = f.get("a");
    assert_eq!(s.title_source, "none");
    assert_eq!(s.prompts, 0);
}

#[test]
fn long_prompt_title_is_cut() {
    let f = Fixture::new();
    f.write("a", &[user(&"word ".repeat(100))]);
    assert!(f.get("a").title.chars().count() <= 120);
}

// ---------- prompt counting ----------

#[test]
fn only_real_prompts_are_counted() {
    let f = Fixture::new();
    let meta = serde_json::json!({ "type": "user", "isMeta": true, "message": { "content": "caveat" } }).to_string();
    let side = serde_json::json!({ "type": "user", "isSidechain": true, "message": { "content": "subagent task" } }).to_string();
    let compact = serde_json::json!({ "type": "user", "isCompactSummary": true, "message": { "content": "summary" } }).to_string();
    f.write(
        "a",
        &[
            meta,
            user("<command-name>/clear</command-name>"),
            user("<local-command-stdout></local-command-stdout>"),
            user("   "),
            user("[Request interrupted by user]"),
            user_blocks(serde_json::json!([{ "type": "tool_result", "tool_use_id": "t", "content": "output" }])),
            side,
            compact,
            user("real one"),
            user_blocks(serde_json::json!([{ "type": "text", "text": "real two" }, { "type": "image" }])),
            assistant("answer"),
        ],
    );
    let s = f.get("a");
    assert_eq!(s.prompts, 2);
    assert_eq!(s.title, "real one", "noise is never used as the title");
}

#[test]
fn word_user_inside_other_lines_is_not_a_prompt() {
    let f = Fixture::new();
    // an assistant line *quoting* "type":"user" must not count
    f.write("a", &[assistant(r#"the field is "type":"user" in JSON"#)]);
    assert_eq!(f.get("a").prompts, 0);
}

// ---------- metadata ----------

#[test]
fn cwd_and_first_timestamp_come_from_first_lines_that_have_them() {
    let f = Fixture::new();
    f.write(
        "a",
        &[
            r#"{"type":"mode","mode":"default"}"#.to_owned(),
            user("hi"),
            serde_json::json!({ "type": "user", "cwd": "/somewhere/else", "timestamp": "2026-12-01T00:00:00Z", "message": { "content": "later" } }).to_string(),
        ],
    );
    let s = f.get("a");
    assert_eq!(s.cwd.as_deref(), Some("/home/u/proj"));
    assert_eq!(s.first_ts.as_deref(), Some("2026-11-01T10:00:00Z"));
    assert_eq!(s.folder, "-home-u");
}

#[test]
fn broken_lines_are_skipped() {
    let f = Fixture::new();
    f.write("a", &[s("{ this is not json"), user("still works"), s(r#"{"type":"user","message":"#)]);
    let s = f.get("a");
    assert_eq!(s.prompts, 1);
    assert_eq!(s.title, "still works");
}

fn s(x: &str) -> String {
    x.to_owned()
}

// ---------- which files count ----------

#[test]
fn only_top_level_jsonl_files_are_sessions() {
    let f = Fixture::new();
    f.write("a", &[user("hi")]);
    // subagent transcripts and other files live in subfolders / other extensions
    let sub = f.root.join("-home-u/a/subagents");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("agent-1.jsonl"), user("sub") + "\n").unwrap();
    std::fs::write(f.root.join("-home-u/notes.md"), "x").unwrap();
    std::fs::write(f.root.join("stray.jsonl"), user("not in a project folder") + "\n").unwrap();
    let ids: Vec<String> = f.scan().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["a"]);
}

#[test]
fn sessions_from_all_project_folders() {
    let f = Fixture::new();
    f.write("a", &[user("one")]);
    let other = f.root.join("-blaze-ERP");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("b.jsonl"), user("two") + "\n").unwrap();
    let mut ids: Vec<String> = f.scan().into_iter().map(|s| s.id).collect();
    ids.sort();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn newest_first() {
    let f = Fixture::new();
    f.write("old", &[user("old")]);
    std::thread::sleep(std::time::Duration::from_millis(20));
    f.write("new", &[user("new")]);
    let ids: Vec<String> = f.scan().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["new", "old"]);
}

#[test]
fn missing_root_gives_empty_list() {
    let f = Fixture::new();
    assert!(scan_root(&f.cache, &f.root.join("nope")).is_empty());
}

// ---------- incremental re-scan ----------

#[test]
fn appended_lines_are_picked_up() {
    let f = Fixture::new();
    f.write("a", &[user("first")]);
    assert_eq!(f.get("a").prompts, 1);
    f.append_raw("a", &(user("second") + "\n" + &ai_title("Now titled") + "\n"));
    let s = f.get("a");
    assert_eq!(s.prompts, 2);
    assert_eq!(s.title, "Now titled");
}

#[test]
fn half_written_line_waits_until_complete() {
    let f = Fixture::new();
    f.write("a", &[user("first")]);
    f.get("a");
    let line = user("second");
    let (head, tail) = line.split_at(line.len() / 2);
    f.append_raw("a", head);
    assert_eq!(f.get("a").prompts, 1, "incomplete line not parsed yet");
    f.append_raw("a", &format!("{tail}\n"));
    assert_eq!(f.get("a").prompts, 2, "completed line parsed exactly once");
    assert_eq!(f.get("a").prompts, 2, "no double counting on another scan");
}

#[test]
fn rewritten_smaller_file_is_parsed_again() {
    let f = Fixture::new();
    f.write("a", &[user("one"), user("two"), user("three"), ai_title("Long chat")]);
    assert_eq!(f.get("a").prompts, 3);
    f.write("a", &[user("fresh")]);
    let s = f.get("a");
    assert_eq!(s.prompts, 1);
    assert_eq!(s.title, "fresh", "old title forgotten");
}

#[test]
fn deleted_session_disappears() {
    let f = Fixture::new();
    f.write("a", &[user("x")]);
    f.write("b", &[user("y")]);
    assert_eq!(f.scan().len(), 2);
    std::fs::remove_file(f.path("a")).unwrap();
    let ids: Vec<String> = f.scan().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["b"]);
    assert_eq!(f.cache.0.lock().unwrap().len(), 1, "cache entry dropped too");
}

#[test]
fn transcripts_are_never_modified() {
    let f = Fixture::new();
    f.write("a", &[user("x"), ai_title("t")]);
    let before = std::fs::read(f.path("a")).unwrap();
    f.scan();
    f.scan();
    assert_eq!(std::fs::read(f.path("a")).unwrap(), before);
}

#[test]
fn big_transcript_scans_fast() {
    let f = Fixture::new();
    let filler = assistant(&"x".repeat(4000));
    let mut lines = vec![user("start")];
    lines.extend(std::iter::repeat(filler).take(5000)); // ~20 MB
    f.write("big", &lines);
    let t = std::time::Instant::now();
    assert_eq!(f.get("big").prompts, 1);
    let first = t.elapsed();
    let t = std::time::Instant::now();
    f.scan();
    let again = t.elapsed();
    assert!(first.as_secs_f64() < 3.0, "first scan took {first:?}");
    assert!(again.as_millis() < 50, "re-scan must only read new bytes, took {again:?}");
}

// ---------- real machine (not run by default) ----------

/// `cargo test -- --ignored --nocapture` prints what the app would show for your own history.
#[test]
#[ignore]
fn print_real_history() {
    let cache = Cache::default();
    let t = std::time::Instant::now();
    let all = scan(&cache);
    println!("{} sessions in {:?}", all.len(), t.elapsed());
    for s in all.iter().take(40) {
        println!("{:<7} {:>4}p {:>10}B {:<40.40} {:?}", s.title_source, s.prompts, s.size, s.title, s.cwd);
    }
}

/// Prints per-session token totals (last 7 days) as JSON lines for cross-checking.
#[test]
#[ignore]
fn print_real_usage() {
    let cache = Cache::default();
    let t = std::time::Instant::now();
    let all = scan(&cache);
    eprintln!("full scan with usage: {:?}", t.elapsed());
    for s in &all {
        for u in &s.usage {
            println!("USAGE {} {} {} {} {} {} {}", s.id, u.day, u.sub, u.tokens.input_tokens, u.tokens.cache_creation_input_tokens, u.tokens.cache_read_input_tokens, u.tokens.output_tokens);
        }
    }
}

// ---------- token usage ----------

fn reply(id: Option<&str>, ts: &str, input: u64, cw: u64, cr: u64, out: u64) -> String {
    let mut msg = serde_json::json!({
        "role": "assistant", "content": [{ "type": "text", "text": "hi" }],
        "usage": { "input_tokens": input, "cache_creation_input_tokens": cw,
                   "cache_read_input_tokens": cr, "output_tokens": out, "service_tier": "standard" }
    });
    if let Some(id) = id {
        msg["id"] = serde_json::json!(id);
    }
    serde_json::json!({ "type": "assistant", "timestamp": ts, "message": msg }).to_string()
}

fn now_ts() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn total(s: &SessionInfo, sub: bool) -> Tokens {
    let mut t = Tokens::default();
    for u in s.usage.iter().filter(|u| u.sub == sub) {
        t.add(u.tokens);
    }
    t
}

#[test]
fn usage_counts_each_reply_once() {
    let f = Fixture::new();
    let ts = now_ts();
    // Claude Code writes one line per content block, repeating the same usage
    f.write("a", &[
        user("go"),
        reply(Some("m1"), &ts, 2, 100, 1000, 30),
        reply(Some("m1"), &ts, 2, 100, 1000, 30),
        reply(Some("m2"), &ts, 1, 0, 500, 10),
    ]);
    let t = total(&f.get("a"), false);
    assert_eq!((t.input_tokens, t.cache_creation_input_tokens, t.cache_read_input_tokens, t.output_tokens), (3, 100, 1500, 40));
}

#[test]
fn later_line_with_bigger_numbers_replaces_earlier() {
    let f = Fixture::new();
    let ts = now_ts();
    f.write("a", &[reply(Some("m1"), &ts, 2, 100, 1000, 5)]);
    assert_eq!(total(&f.get("a"), false).output_tokens, 5);
    f.append_raw("a", &(reply(Some("m1"), &ts, 2, 100, 1000, 80) + "\n"));
    let t = total(&f.get("a"), false);
    assert_eq!(t.output_tokens, 80, "replaced, not added");
    assert_eq!(t.cache_read_input_tokens, 1000);
}

#[test]
fn replies_without_id_are_each_counted() {
    let f = Fixture::new();
    let ts = now_ts();
    f.write("a", &[reply(None, &ts, 1, 0, 0, 10), reply(None, &ts, 1, 0, 0, 10)]);
    assert_eq!(total(&f.get("a"), false).output_tokens, 20);
}

#[test]
fn usage_is_split_by_local_day_and_old_days_dropped() {
    let f = Fixture::new();
    let today = chrono::Local::now();
    let yesterday = (today - chrono::Duration::days(1)).with_timezone(&chrono::Utc);
    let old = (today - chrono::Duration::days(30)).with_timezone(&chrono::Utc);
    f.write("a", &[
        reply(Some("m1"), &now_ts(), 0, 0, 0, 10),
        reply(Some("m2"), &yesterday.to_rfc3339(), 0, 0, 0, 20),
        reply(Some("m3"), &old.to_rfc3339(), 0, 0, 0, 999),
    ]);
    let s = f.get("a");
    let day = |d: chrono::DateTime<chrono::Local>| d.format("%Y-%m-%d").to_string();
    let out_on = |d: String| s.usage.iter().filter(|u| u.day == d).map(|u| u.tokens.output_tokens).sum::<u64>();
    assert_eq!(out_on(day(today)), 10);
    assert_eq!(out_on(day(today - chrono::Duration::days(1))), 20);
    assert_eq!(s.usage.len(), 2, "only the last 7 days are reported");
}

#[test]
fn subagent_usage_is_reported_separately() {
    let f = Fixture::new();
    let ts = now_ts();
    f.write("a", &[user("go"), reply(Some("m1"), &ts, 1, 0, 0, 10)]);
    let sub = f.root.join("-home-u/a/subagents");
    std::fs::create_dir_all(&sub).unwrap();
    let side = |id: &str, out: u64| {
        let mut v: serde_json::Value = serde_json::from_str(&reply(Some(id), &ts, 0, 0, 0, out)).unwrap();
        v["isSidechain"] = serde_json::json!(true);
        v.to_string() + "\n"
    };
    std::fs::write(sub.join("agent-1.jsonl"), side("s1", 100) + &side("s1", 100)).unwrap();
    std::fs::write(sub.join("agent-2.jsonl"), side("s2", 50)).unwrap();
    std::fs::write(sub.join("agent-2.meta.json"), "{}").unwrap();
    let s = f.get("a");
    assert_eq!(total(&s, false).output_tokens, 10);
    assert_eq!(total(&s, true).output_tokens, 150);
    assert_eq!(s.prompts, 1, "subagent files never add prompts");
}

#[test]
fn quoted_usage_text_is_not_counted() {
    let f = Fixture::new();
    // a user message *talking about* usage JSON: quotes are escaped inside strings
    f.write("a", &[user(r#"why is "usage":{"output_tokens":999} so high? "type":"assistant""#)]);
    assert_eq!(total(&f.get("a"), false), Tokens::default());
}

#[test]
fn rewritten_file_resets_usage() {
    let f = Fixture::new();
    let ts = now_ts();
    f.write("a", &[reply(Some("m1"), &ts, 0, 0, 0, 500), reply(Some("m2"), &ts, 0, 0, 0, 500)]);
    assert_eq!(total(&f.get("a"), false).output_tokens, 1000);
    f.write("a", &[reply(Some("m9"), &ts, 0, 0, 0, 7)]);
    assert_eq!(total(&f.get("a"), false).output_tokens, 7);
}

#[test]
fn local_day_converts_timezones() {
    let d = local_day("2026-11-21T12:00:00Z").unwrap();
    assert_eq!(d.len(), 10);
    assert!(local_day("not a time").is_none());
}

#[test]
fn subagent_rows_carry_agent_type_and_model() {
    let f = Fixture::new();
    let ts = now_ts();
    f.write("a", &[user("go"), reply(Some("m1"), &ts, 1, 0, 0, 10)]);
    let sub = f.root.join("-home-u/a/subagents");
    std::fs::create_dir_all(&sub).unwrap();
    let side = |id: &str, model: &str, out: u64| {
        let mut v: serde_json::Value = serde_json::from_str(&reply(Some(id), &ts, 0, 0, 0, out)).unwrap();
        v["isSidechain"] = serde_json::json!(true);
        v["message"]["model"] = serde_json::json!(model);
        v.to_string() + "\n"
    };
    std::fs::write(sub.join("agent-1.jsonl"), side("s1", "claude-haiku-5-5", 100)).unwrap();
    std::fs::write(sub.join("agent-1.meta.json"), r#"{"agentType":"sbx-searcher","isBuiltIn":false}"#).unwrap();
    std::fs::write(sub.join("agent-2.jsonl"), side("s2", "<synthetic>", 5)).unwrap(); // no meta file
    let s = f.get("a");
    let row = |agent: &str| s.usage.iter().find(|u| u.agent.as_deref() == Some(agent)).cloned();
    let searcher = row("sbx-searcher").expect("typed row");
    assert!(searcher.sub);
    assert_eq!(searcher.model.as_deref(), Some("claude-haiku-5-5"));
    assert_eq!(searcher.tokens.output_tokens, 100);
    // meta file's model wins over model names seen in the transcript
    std::fs::write(sub.join("agent-1.meta.json"), r#"{"agentType":"sbx-searcher","model":"claude-haiku-meta"}"#).unwrap();
    let s = f.get("a");
    let row = |agent: &str| s.usage.iter().find(|u| u.agent.as_deref() == Some(agent)).cloned();
    assert_eq!(row("sbx-searcher").unwrap().model.as_deref(), Some("claude-haiku-meta"));
    let unknown = row("subagent").expect("falls back to 'subagent'");
    assert_eq!(unknown.model, None, "placeholder model names are ignored");
    let own = s.usage.iter().find(|u| !u.sub).unwrap();
    assert_eq!(own.agent, None);
}

#[test]
fn empty_subagent_file_adds_no_rows() {
    let f = Fixture::new();
    f.write("a", &[user("go")]);
    let sub = f.root.join("-home-u/a/subagents");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("agent-1.jsonl"), "").unwrap();
    assert!(f.get("a").usage.is_empty());
}

fn asked(id: &str, ts: &str) -> String {
    serde_json::json!({ "type": "user", "uuid": id, "timestamp": ts, "cwd": "/p", "message": { "role": "user", "content": id } }).to_string()
}

fn copied_from(ids: &[&str]) -> String {
    let s: Vec<_> = ids.iter().map(|i| serde_json::json!({ "type": "claude_code_session", "id": i, "via": "fork" })).collect();
    format!(r#"{{"type":"derived-from","v":1,"sessions":{}}}"#, serde_json::Value::from(s))
}

fn replaced_in(f: &Fixture, id: &str) -> Option<String> {
    scan_root(&f.cache, &f.root).into_iter().find(|s| s.id == id).unwrap().replaced_by
}

#[test]
fn the_time_is_that_of_the_last_message_not_of_the_file() {
    let f = Fixture::new();
    f.write("a", &[user("hi"), assistant("yo"), r#"{"type":"cost-state","sessionId":"a"}"#.into()]);
    f.write("b", &[asked("q", "2026-11-02T10:00:00Z")]);
    let all = scan_root(&f.cache, &f.root);
    assert_eq!(all.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(all[1].last_at, millis("2026-11-01T10:00:05Z").unwrap());
}

#[test]
fn an_edited_chat_is_replaced_by_its_copy_until_you_write_in_it_again() {
    let f = Fixture::new();
    let (q1, q2) = (asked("q1", "2026-11-01T10:00:00Z"), asked("q2", "2026-11-01T10:05:00Z"));
    f.write("a", &[q1.clone(), q2]);
    f.write("b", &[copied_from(&["a"]), q1.clone()]);
    assert_eq!(replaced_in(&f, "a"), None, "the copy has nothing of its own yet");
    f.write("b", &[copied_from(&["a"]), q1.clone(), asked("q2b", "2026-11-01T10:06:00Z")]);
    // the copy between b and c was deleted
    f.write("c", &[copied_from(&["a", "b", "gone"]), q1, asked("q3", "2026-11-01T10:09:00Z")]);
    assert_eq!(replaced_in(&f, "a").as_deref(), Some("b"));
    assert_eq!(replaced_in(&f, "b").as_deref(), Some("c"));
    assert_eq!(replaced_in(&f, "c"), None);
    let mut file = std::fs::OpenOptions::new().append(true).open(f.path("a")).unwrap();
    writeln!(file, "{}", asked("again", "2026-11-01T11:00:00Z")).unwrap();
    assert_eq!(replaced_in(&f, "a"), None, "used again: a chat of its own");
}

fn reply_now(id: &str, out: u64) -> String {
    serde_json::json!({ "type": "assistant", "timestamp": chrono::Utc::now().to_rfc3339(),
        "message": { "id": id, "role": "assistant", "content": [], "usage": { "input_tokens": 0, "output_tokens": out } } })
    .to_string()
}

#[test]
fn replies_copied_by_an_edit_count_once() {
    let f = Fixture::new();
    f.write("a", &[reply_now("m1", 100), reply_now("m2", 10)]);
    f.write("b", &[copied_from(&["a"]), reply_now("m1", 100), reply_now("m3", 5)]);
    f.write("c", &[copied_from(&["a", "b"]), reply_now("m1", 100), reply_now("m3", 5), reply_now("m4", 2)]);
    let out = |f: &Fixture| {
        let mut v: Vec<_> = scan_root(&f.cache, &f.root).into_iter().map(|s| (s.id, s.usage.iter().map(|u| u.tokens.output_tokens).sum::<u64>())).collect();
        v.sort();
        v
    };
    assert_eq!(out(&f), [("a".to_string(), 110), ("b".into(), 5), ("c".into(), 2)]);
    assert_eq!(out(&f), out(&f), "the same on every scan");
    std::fs::remove_file(f.path("a")).unwrap();
    assert_eq!(out(&f), [("b".to_string(), 105), ("c".into(), 2)], "the first one deleted: the next one has it");
}

/// Real data: cargo test --lib real_usage -- --ignored --nocapture
#[test]
#[ignore]
fn real_usage_per_chat() {
    let root = crate::chats::claude_dir().unwrap().join("projects");
    for s in scan_root(&Cache::default(), &root) {
        let mut d: BTreeMap<String, Tokens> = BTreeMap::new();
        s.usage.iter().filter(|u| !u.sub).for_each(|u| d.entry(u.day.clone()).or_default().add(u.tokens));
        for (day, t) in d {
            println!("USE {} {day} {} {} {} {}", s.id, t.input_tokens, t.cache_creation_input_tokens, t.cache_read_input_tokens, t.output_tokens);
        }
    }
}
