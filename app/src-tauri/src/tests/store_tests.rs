//! Projects / nodes / links / roles on disk. Every test gets its own temp folder and its own
//! registry file (thread-local override), so nothing touches ~/.config or real projects.

use super::*;
use tempfile::TempDir;

struct Env {
    _tmp: TempDir,
    base: PathBuf,
}

impl Env {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path().to_path_buf();
        TEST_REGISTRY.with(|t| *t.borrow_mut() = Some(base.join("config/projects.json")));
        Env { _tmp: tmp, base }
    }

    /// A fresh project folder, registered in the app.
    fn project(&self, name: &str) -> ProjectMeta {
        let root = self.base.join(name);
        std::fs::create_dir_all(&root).unwrap();
        add_project(root.to_string_lossy().into_owned(), None).unwrap()
    }
}

fn s(x: &str) -> String {
    x.to_owned()
}

fn view(id: &str) -> ProjectView {
    list_projects().unwrap().into_iter().find(|p| p.meta.id == id).expect("project listed")
}

fn session_ids(n: &Node) -> Vec<&str> {
    n.sessions.iter().map(|s| s.id.as_str()).collect()
}

// ---------- slugs ----------

#[test]
fn slug_makes_safe_folder_names() {
    assert_eq!(slug("Dev"), "dev");
    assert_eq!(slug("  Test  Runner! "), "test-runner");
    assert_eq!(slug("a/b\\c..d"), "a-b-c-d");
    assert_eq!(slug("ünïcode ✓"), "n-code");
    assert_eq!(slug("!!!"), "node");
    assert_eq!(slug(""), "node");
    assert!(slug(&"x".repeat(100)).len() <= 32);
}

// ---------- projects ----------

#[test]
fn add_project_writes_registry_and_sandbox() {
    let env = Env::new();
    let p = env.project("Crozlink");
    assert_eq!(p.name, "Crozlink");
    assert!(p.id.starts_with("crozlink-"));
    assert!(Path::new(&p.root).join(".sandbox/project.json").exists());
    assert!(env.base.join("config/projects.json").exists());
    assert_eq!(list_projects().unwrap().len(), 1);
}

#[test]
fn add_project_uses_given_name() {
    let env = Env::new();
    let root = env.base.join("folder");
    std::fs::create_dir_all(&root).unwrap();
    let p = add_project(root.to_string_lossy().into_owned(), Some(s("My App"))).unwrap();
    assert_eq!(p.name, "My App");
}

#[test]
fn add_project_twice_returns_same_project() {
    let env = Env::new();
    let a = env.project("p");
    let b = add_project(a.root.clone(), None).unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(list_projects().unwrap().len(), 1);
}

#[test]
fn add_project_ignores_trailing_slash() {
    let env = Env::new();
    let a = env.project("p");
    let b = add_project(format!("{}/", a.root), None).unwrap();
    assert_eq!(a.id, b.id);
}

#[test]
fn add_project_rejects_missing_folder() {
    let env = Env::new();
    let err = add_project(env.base.join("nope").to_string_lossy().into_owned(), None).unwrap_err();
    assert!(err.contains("not a folder"));
}

#[test]
fn removed_project_keeps_data_and_comes_back_on_readd() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    remove_project(p.id.clone()).unwrap();
    assert!(list_projects().unwrap().is_empty());
    assert!(Path::new(&p.root).join(".sandbox/nodes/dev/node.json").exists(), "data stays on disk");

    let again = add_project(p.root.clone(), None).unwrap();
    assert_eq!(again.id, p.id, "same id restored from .sandbox");
    assert_eq!(view(&p.id).nodes.len(), 1);
}

#[test]
fn unreadable_project_is_listed_with_error_not_failure() {
    let env = Env::new();
    let good = env.project("good");
    let bad = env.project("bad");
    add_node(bad.id.clone(), s("Dev"), None).unwrap();
    // corrupt a node file (e.g. half-written by hand)
    std::fs::write(Path::new(&bad.root).join(".sandbox/nodes/dev/node.json"), "{ not json").unwrap();
    let all = list_projects().unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.iter().find(|p| p.meta.id == bad.id).unwrap().error.is_some());
    assert!(all.iter().find(|p| p.meta.id == good.id).unwrap().error.is_none());
}

#[test]
fn project_whose_folder_vanished_still_lists() {
    let env = Env::new();
    let p = env.project("gone");
    std::fs::remove_dir_all(&p.root).unwrap(); // e.g. drive unmounted
    let v = view(&p.id);
    assert!(v.nodes.is_empty());
}

// ---------- nodes ----------

#[test]
fn add_node_defaults() {
    let env = Env::new();
    let p = env.project("p");
    let n = add_node(p.id.clone(), s("  Dev  "), None).unwrap();
    assert_eq!(n.id, "dev");
    assert_eq!(n.label, "Dev");
    assert_eq!(n.launch_cwd, p.root, "new chats start in the project root");
    assert!(n.sessions.is_empty());
}

#[test]
fn add_node_with_custom_launch_cwd() {
    let env = Env::new();
    let p = env.project("p");
    let n = add_node(p.id.clone(), s("Old"), Some(s("/home/someone"))).unwrap();
    assert_eq!(n.launch_cwd, "/home/someone");
}

#[test]
fn node_ids_are_unique() {
    let env = Env::new();
    let p = env.project("p");
    let ids: Vec<String> = (0..3).map(|_| add_node(p.id.clone(), s("Dev"), None).unwrap().id).collect();
    assert_eq!(ids, ["dev", "dev-2", "dev-3"]);
}

#[test]
fn nodes_list_in_creation_order() {
    let env = Env::new();
    let p = env.project("p");
    for l in ["Zeta", "Alpha", "Mid"] {
        add_node(p.id.clone(), s(l), None).unwrap(); // same millisecond on purpose
    }
    let labels: Vec<String> = view(&p.id).nodes.into_iter().map(|n| n.node.label).collect();
    assert_eq!(labels, ["Zeta", "Alpha", "Mid"]);
}

#[test]
fn add_node_to_unknown_project_fails() {
    let _env = Env::new();
    assert!(add_node(s("nope"), s("Dev"), None).unwrap_err().contains("unknown project"));
}

#[test]
fn rename_node_keeps_id() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    rename_node(p.id.clone(), s("dev"), s(" Builder ")).unwrap();
    let n = &view(&p.id).nodes[0].node;
    assert_eq!((n.id.as_str(), n.label.as_str()), ("dev", "Builder"));
}

#[test]
fn delete_node_removes_it_and_its_links() {
    let env = Env::new();
    let p = env.project("p");
    for l in ["A", "B", "C"] {
        add_node(p.id.clone(), s(l), None).unwrap();
    }
    let mut g = Graph::default();
    for id in ["a", "b", "c"] {
        g.positions.insert(s(id), Pos { x: 1.0, y: 2.0 });
    }
    g.links = vec![
        Link { id: s("a->b"), from: s("a"), to: s("b"), auto: false },
        Link { id: s("b->c"), from: s("b"), to: s("c"), auto: false },
        Link { id: s("a->c"), from: s("a"), to: s("c"), auto: false },
    ];
    save_graph(p.id.clone(), g).unwrap();

    delete_node(p.id.clone(), s("b")).unwrap();

    let ids: Vec<String> = view(&p.id).nodes.into_iter().map(|n| n.node.id).collect();
    assert_eq!(ids, ["a", "c"]);
    let g = get_graph(p.id.clone()).unwrap();
    assert!(!g.positions.contains_key("b"));
    assert_eq!(g.links.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["a->c"]);
}

#[test]
fn delete_unknown_node_is_harmless() {
    let env = Env::new();
    let p = env.project("p");
    delete_node(p.id.clone(), s("ghost")).unwrap();
}

#[test]
fn delete_node_cannot_escape_the_nodes_folder() {
    let env = Env::new();
    let p = env.project("p");
    let precious = Path::new(&p.root).join("src");
    std::fs::create_dir_all(&precious).unwrap();
    // "../../src" has no node.json, so nothing may be deleted
    delete_node(p.id.clone(), s("../../src")).unwrap();
    assert!(precious.exists());
}

// ---------- linking chats ----------

#[test]
fn link_to_new_node_creates_it() {
    let env = Env::new();
    let p = env.project("p");
    let n = link_session(p.id.clone(), None, Some(s("BrainRoot dev")), s("s1"), s("/home/u")).unwrap();
    assert_eq!(n.id, "brainroot-dev");
    assert_eq!(n.sessions[0].cwd, "/home/u", "chat keeps its own folder for resume");
    assert_eq!(n.launch_cwd, p.root);
}

#[test]
fn link_appends_and_last_is_active() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    for id in ["s1", "s2", "s3"] {
        link_session(p.id.clone(), Some(s("dev")), None, s(id), s("/x")).unwrap();
    }
    // re-linking an existing chat moves it to the end (makes it active)
    let n = link_session(p.id.clone(), Some(s("dev")), None, s("s1"), s("/x")).unwrap();
    assert_eq!(session_ids(&n), ["s2", "s3", "s1"]);
}

#[test]
fn a_chat_belongs_to_one_node_only() {
    let env = Env::new();
    let p = env.project("p");
    let q = env.project("q");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    add_node(q.id.clone(), s("Test"), None).unwrap();
    link_session(p.id.clone(), Some(s("dev")), None, s("s1"), s("/x")).unwrap();
    link_session(q.id.clone(), Some(s("test")), None, s("s1"), s("/x")).unwrap();
    assert!(view(&p.id).nodes[0].node.sessions.is_empty(), "moved out of the old project");
    assert_eq!(session_ids(&view(&q.id).nodes[0].node), ["s1"]);
}

#[test]
fn moving_a_chat_within_a_project() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("A"), None).unwrap();
    add_node(p.id.clone(), s("B"), None).unwrap();
    link_session(p.id.clone(), Some(s("a")), None, s("s1"), s("/x")).unwrap();
    link_session(p.id.clone(), Some(s("b")), None, s("s1"), s("/x")).unwrap();
    let v = view(&p.id);
    assert!(v.nodes[0].node.sessions.is_empty());
    assert_eq!(session_ids(&v.nodes[1].node), ["s1"]);
}

#[test]
fn link_to_missing_node_fails() {
    let env = Env::new();
    let p = env.project("p");
    assert!(link_session(p.id.clone(), Some(s("ghost")), None, s("s1"), s("/x")).is_err());
}

#[test]
fn unlink_removes_only_that_chat() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    link_session(p.id.clone(), Some(s("dev")), None, s("s1"), s("/x")).unwrap();
    link_session(p.id.clone(), Some(s("dev")), None, s("s2"), s("/x")).unwrap();
    unlink_session(p.id.clone(), s("dev"), s("s1")).unwrap();
    assert_eq!(session_ids(&view(&p.id).nodes[0].node), ["s2"]);
}

// ---------- graph ----------

#[test]
fn graph_defaults_to_empty() {
    let env = Env::new();
    let p = env.project("p");
    let g = get_graph(p.id.clone()).unwrap();
    assert!(g.positions.is_empty() && g.links.is_empty());
}

#[test]
fn graph_roundtrip() {
    let env = Env::new();
    let p = env.project("p");
    let mut g = Graph::default();
    g.positions.insert(s("dev"), Pos { x: 12.5, y: -40.0 });
    g.links.push(Link { id: s("dev->test"), from: s("dev"), to: s("test"), auto: false });
    save_graph(p.id.clone(), g).unwrap();
    let back = get_graph(p.id.clone()).unwrap();
    let pos = back.positions["dev"];
    assert_eq!((pos.x, pos.y), (12.5, -40.0));
    assert_eq!(back.links[0].from, "dev");
    assert_eq!(back.links[0].to, "test");
}

#[test]
fn graph_with_missing_fields_still_loads() {
    let env = Env::new();
    let p = env.project("p");
    std::fs::write(Path::new(&p.root).join(".sandbox/graph.json"), "{}").unwrap();
    assert!(get_graph(p.id.clone()).unwrap().links.is_empty());
}

// ---------- roles ----------

#[test]
fn role_is_empty_until_set() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    assert_eq!(get_role(p.id.clone(), s("dev")).unwrap(), "");
    assert!(!view(&p.id).nodes[0].has_role);
}

#[test]
fn role_roundtrip_and_has_role() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    let text = "You are the dev chat.\nNever commit.\n✓ unicode ok";
    set_role(p.id.clone(), s("dev"), s(text)).unwrap();
    assert_eq!(get_role(p.id.clone(), s("dev")).unwrap(), text);
    assert!(view(&p.id).nodes[0].has_role);
    assert!(Path::new(&p.root).join(".sandbox/nodes/dev/ROLE.md").exists());
}

#[test]
fn whitespace_role_does_not_count() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_role(p.id.clone(), s("dev"), s("  \n\t ")).unwrap();
    assert!(!view(&p.id).nodes[0].has_role);
}

#[test]
fn role_for_unknown_node_is_rejected() {
    let env = Env::new();
    let p = env.project("p");
    assert!(set_role(p.id.clone(), s("ghost"), s("x")).is_err());
    assert!(!Path::new(&p.root).join(".sandbox/nodes/ghost").exists());
}

#[test]
fn deleting_node_deletes_its_role() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_role(p.id.clone(), s("dev"), s("x")).unwrap();
    delete_node(p.id.clone(), s("dev")).unwrap();
    // a new node with the same name starts clean
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    assert_eq!(get_role(p.id.clone(), s("dev")).unwrap(), "");
}

// ---------- file safety ----------

#[test]
fn writes_leave_no_temp_files() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_role(p.id.clone(), s("dev"), s("x")).unwrap();
    save_graph(p.id.clone(), Graph::default()).unwrap();
    let mut stack = vec![PathBuf::from(&p.root)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let path = e.path();
            assert!(!path.to_string_lossy().ends_with(".tmp"), "leftover {path:?}");
            if path.is_dir() {
                stack.push(path);
            }
        }
    }
}

// ---------- budgets ----------

#[test]
fn nodes_start_without_budget() {
    let env = Env::new();
    let p = env.project("p");
    let n = add_node(p.id.clone(), s("Dev"), None).unwrap();
    assert!(n.budget.is_none() && n.override_day.is_none());
}

#[test]
fn budget_set_change_clear() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_budget(p.id.clone(), s("dev"), Some(Budget { daily_tokens: 200_000, mode: s("block") })).unwrap();
    assert_eq!(view(&p.id).nodes[0].node.budget, Some(Budget { daily_tokens: 200_000, mode: s("block") }));
    set_budget(p.id.clone(), s("dev"), None).unwrap();
    assert!(view(&p.id).nodes[0].node.budget.is_none());
}

#[test]
fn bad_budgets_are_rejected() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    assert!(set_budget(p.id.clone(), s("dev"), Some(Budget { daily_tokens: 0, mode: s("warn") })).is_err());
    assert!(set_budget(p.id.clone(), s("dev"), Some(Budget { daily_tokens: 5, mode: s("explode") })).is_err());
    assert!(set_budget(p.id.clone(), s("ghost"), None).is_err());
}

#[test]
fn override_day_roundtrip() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_budget_override(p.id.clone(), s("dev"), Some(s("2026-11-21"))).unwrap();
    assert_eq!(view(&p.id).nodes[0].node.override_day.as_deref(), Some("2026-11-21"));
    set_budget_override(p.id.clone(), s("dev"), None).unwrap();
    assert!(view(&p.id).nodes[0].node.override_day.is_none());
}

#[test]
fn budget_survives_linking_and_renaming() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_budget(p.id.clone(), s("dev"), Some(Budget { daily_tokens: 9, mode: s("warn") })).unwrap();
    link_session(p.id.clone(), Some(s("dev")), None, s("s1"), s("/x")).unwrap();
    rename_node(p.id.clone(), s("dev"), s("Builder")).unwrap();
    assert_eq!(view(&p.id).nodes[0].node.budget.as_ref().unwrap().daily_tokens, 9);
}

#[test]
fn old_node_files_without_budget_fields_still_load() {
    let env = Env::new();
    let p = env.project("p");
    let dir = Path::new(&p.root).join(".sandbox/nodes/old");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("node.json"), r#"{"id":"old","label":"Old","sessions":[],"launchCwd":"/x","created":1}"#).unwrap();
    assert_eq!(view(&p.id).nodes[0].node.label, "Old");
}

// ---------- subagents & model ----------

fn agent(name: &str, model: &str, tools: Option<Vec<&str>>) -> AgentDef {
    AgentDef {
        name: s(name),
        description: s("Finds files"),
        prompt: s("You search."),
        tools: tools.map(|t| t.into_iter().map(s).collect()),
        model: s(model),
    }
}

#[test]
fn nodes_start_without_subagents() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    assert!(view(&p.id).nodes[0].agents.is_empty());
}

#[test]
fn subagents_roundtrip() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    let list = vec![agent("searcher", "haiku", Some(vec!["Glob", "Grep", "Read"])), agent("reviewer", "inherit", None)];
    set_agents(p.id.clone(), s("dev"), list.clone()).unwrap();
    assert_eq!(view(&p.id).nodes[0].agents, list);
    set_agents(p.id.clone(), s("dev"), vec![]).unwrap();
    assert!(view(&p.id).nodes[0].agents.is_empty());
}

#[test]
fn subagent_validation() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    let bad = |a: AgentDef| set_agents(p.id.clone(), s("dev"), vec![a]).unwrap_err();
    assert!(bad(agent("Has Space", "haiku", None)).contains("lowercase"));
    assert!(bad(agent("x", "haiku", None)).contains("lowercase"), "too short");
    assert!(bad(agent("9lives", "haiku", None)).contains("lowercase"));
    assert!(bad(agent("ok-name", "gpt-4", None)).contains("unknown model"));
    assert!(bad(agent("ok-name", "haiku", Some(vec![]))).contains("at least one tool"));
    let mut no_desc = agent("ok-name", "haiku", None);
    no_desc.description = s("  ");
    assert!(bad(no_desc).contains("description"));
    let mut no_prompt = agent("ok-name", "haiku", None);
    no_prompt.prompt = s("");
    assert!(bad(no_prompt).contains("prompt"));
    let dup = set_agents(p.id.clone(), s("dev"), vec![agent("same", "haiku", None), agent("same", "opus", None)]);
    assert!(dup.unwrap_err().contains("two subagents"));
    assert!(set_agents(p.id.clone(), s("ghost"), vec![]).is_err());
    // full model ids are fine
    set_agents(p.id.clone(), s("dev"), vec![agent("ok-name", "claude-haiku-5-5", None)]).unwrap();
}

#[test]
fn subagents_are_per_node() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    add_node(p.id.clone(), s("Test"), None).unwrap();
    set_agents(p.id.clone(), s("dev"), vec![agent("searcher", "haiku", None)]).unwrap();
    let v = view(&p.id);
    assert_eq!(v.nodes[0].agents.len(), 1);
    assert!(v.nodes[1].agents.is_empty());
    assert!(!Path::new(&p.root).join(".claude/agents").exists(), "project's shared agents folder untouched");
}

#[test]
fn node_model_set_and_clear() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    set_node_model(p.id.clone(), s("dev"), Some(s("sonnet"))).unwrap();
    assert_eq!(view(&p.id).nodes[0].node.model.as_deref(), Some("sonnet"));
    assert!(set_node_model(p.id.clone(), s("dev"), Some(s("inherit"))).is_err());
    assert!(set_node_model(p.id.clone(), s("dev"), Some(s("rm -rf"))).is_err());
    set_node_model(p.id.clone(), s("dev"), None).unwrap();
    assert!(view(&p.id).nodes[0].node.model.is_none());
}

#[test]
fn broken_agents_file_means_no_agents_not_an_error() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    std::fs::write(Path::new(&p.root).join(".sandbox/nodes/dev/agents.json"), "[{ broken").unwrap();
    let v = view(&p.id);
    assert!(v.error.is_none());
    assert!(v.nodes[0].agents.is_empty());
}

// ---------- notes, archive, auto links ----------

#[test]
fn project_notes_roundtrip() {
    let env = Env::new();
    let p = env.project("p");
    assert_eq!(get_notes(p.id.clone()).unwrap(), "");
    set_notes(p.id.clone(), s("# Status\n- next: ship ✓")).unwrap();
    assert_eq!(get_notes(p.id.clone()).unwrap(), "# Status\n- next: ship ✓");
    assert!(Path::new(&p.root).join(".sandbox/NOTES.md").exists());
}

#[test]
fn archive_add_remove_and_validate() {
    let _env = Env::new();
    let a = s("aaaaaaaa-1111-2222-3333-444444444444");
    let b = s("bbbbbbbb-1111-2222-3333-444444444444");
    assert!(get_archived().unwrap().is_empty());
    set_archived(vec![a.clone(), b.clone()], true).unwrap();
    set_archived(vec![a.clone()], true).unwrap(); // no duplicates
    assert_eq!(get_archived().unwrap(), [b.clone(), a.clone()]);
    set_archived(vec![b.clone()], false).unwrap();
    assert_eq!(get_archived().unwrap(), [a]);
    assert!(set_archived(vec![s("../x")], true).is_err());
}

#[test]
fn link_auto_flag_roundtrip_and_defaults_off() {
    let env = Env::new();
    let p = env.project("p");
    let g: Graph = serde_json::from_value(serde_json::json!({
        "links": [{ "id": "a->b", "from": "a", "to": "b", "auto": true }, { "id": "b->a", "from": "b", "to": "a" }]
    }))
    .unwrap();
    save_graph(p.id.clone(), g).unwrap();
    let back = get_graph(p.id.clone()).unwrap();
    assert!(back.links[0].auto);
    assert!(!back.links[1].auto, "old graphs without the flag stay manual");
}

// ---------- project + app settings ----------

#[test]
fn budget_aware_is_off_by_default_and_toggles() {
    let env = Env::new();
    let p = env.project("p");
    assert!(!view(&p.id).meta.budget_aware);
    set_budget_aware(p.id.clone(), true).unwrap();
    assert!(view(&p.id).meta.budget_aware);
    // survives remove + re-add (stored in .sandbox/project.json too)
    remove_project(p.id.clone()).unwrap();
    add_project(p.root.clone(), None).unwrap();
    assert!(view(&p.id).meta.budget_aware);
    set_budget_aware(p.id.clone(), false).unwrap();
    assert!(!view(&p.id).meta.budget_aware);
    assert!(set_budget_aware(s("nope"), true).is_err());
}

#[test]
fn settings_default_roundtrip_and_validation() {
    let env = Env::new();
    assert_eq!(get_settings(), Settings::default());
    let prog = env.base.join("my-claude");
    std::fs::write(&prog, "#!/bin/sh\n").unwrap();
    set_settings(Settings { claude_path: Some(prog.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    assert_eq!(get_settings().claude_path.as_deref(), Some(prog.to_string_lossy().as_ref()));
    assert!(set_settings(Settings { claude_path: Some(s("relative/claude")), ..Default::default() }).is_err());
    assert!(set_settings(Settings { claude_path: Some(env.base.join("missing").to_string_lossy().into_owned()), ..Default::default() }).is_err());
    set_settings(Settings { claude_path: None, ..Default::default() }).unwrap();
    assert_eq!(get_settings().claude_path, None);
}

// ---------- Yeacrew: board windows, project name / colour ----------

#[test]
fn board_windows_roundtrip_and_old_graphs_load() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    let g: Graph = serde_json::from_value(serde_json::json!({
        "positions": { "dev": { "x": 10, "y": 20 } },
        "links": [],
        "windows": { "dev": { "open": true, "w": 520, "h": 360 } }
    }))
    .unwrap();
    save_graph(p.id.clone(), g).unwrap();
    let back = get_graph(p.id.clone()).unwrap();
    assert_eq!(back.windows["dev"], Win { open: true, w: 520.0, h: 360.0 });
    // a graph written before windows existed still loads
    std::fs::write(Path::new(&p.root).join(".sandbox/graph.json"), r#"{"positions":{},"links":[]}"#).unwrap();
    assert!(get_graph(p.id.clone()).unwrap().windows.is_empty());
}

#[test]
fn deleting_a_role_drops_its_window() {
    let env = Env::new();
    let p = env.project("p");
    add_node(p.id.clone(), s("Dev"), None).unwrap();
    let g: Graph = serde_json::from_value(serde_json::json!({ "windows": { "dev": { "open": true, "w": 1, "h": 1 } } })).unwrap();
    save_graph(p.id.clone(), g).unwrap();
    delete_node(p.id.clone(), s("dev")).unwrap();
    assert!(get_graph(p.id.clone()).unwrap().windows.is_empty());
}

#[test]
fn project_rename_and_accent() {
    let env = Env::new();
    let p = env.project("p");
    rename_project(p.id.clone(), s("  BrainRoot  ")).unwrap();
    assert_eq!(view(&p.id).meta.name, "BrainRoot");
    assert!(rename_project(p.id.clone(), s(" ")).is_err());
    set_project_accent(p.id.clone(), Some(s("#A78BFA"))).unwrap();
    assert_eq!(view(&p.id).meta.accent.as_deref(), Some("#a78bfa"));
    for bad in ["a78bfa", "#xyzxyz", "#fff", "red"] {
        assert!(set_project_accent(p.id.clone(), Some(s(bad))).is_err(), "{bad}");
    }
    set_project_accent(p.id.clone(), None).unwrap();
    assert!(view(&p.id).meta.accent.is_none());
    // survives remove + re-add (kept in .sandbox/project.json)
    set_project_accent(p.id.clone(), Some(s("#2dd4bf"))).unwrap();
    remove_project(p.id.clone()).unwrap();
    add_project(p.root.clone(), None).unwrap();
    assert_eq!(view(&p.id).meta.accent.as_deref(), Some("#2dd4bf"));
    assert_eq!(view(&p.id).meta.name, "BrainRoot");
}
