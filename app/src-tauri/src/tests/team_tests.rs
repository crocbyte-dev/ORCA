//! Team roles: size and members in node.json, the team channel and the project conversation.

use super::*;
use crate::store::{self, Graph, TEST_REGISTRY};
use tempfile::TempDir;

struct Env {
    _tmp: TempDir,
    pid: String,
}

fn s(x: &str) -> String {
    x.to_owned()
}

/// Project with roles Creative (team of 3, sessions a b c) and Dev, link creative->dev.
fn setup() -> Env {
    let tmp = TempDir::new().unwrap();
    TEST_REGISTRY.with(|t| *t.borrow_mut() = Some(tmp.path().join("config/projects.json")));
    let root = tmp.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let p = store::add_project(root.to_string_lossy().into_owned(), None).unwrap();
    store::add_node(p.id.clone(), s("Creative"), None).unwrap();
    store::add_node(p.id.clone(), s("Dev"), None).unwrap();
    for sid in ["a", "b", "c"] {
        store::link_session(p.id.clone(), Some(s("creative")), None, s(sid), s("/tmp")).unwrap();
    }
    store::set_team(p.id.clone(), s("creative"), 3).unwrap();
    store::set_members(p.id.clone(), s("creative"), vec![s("a"), s("b"), s("c")]).unwrap();
    let g: Graph = serde_json::from_value(serde_json::json!({
        "links": [{ "id": "creative->dev", "from": "creative", "to": "dev" }]
    }))
    .unwrap();
    store::save_graph(p.id.clone(), g).unwrap();
    Env { _tmp: tmp, pid: p.id }
}

fn node(e: &Env, id: &str) -> serde_json::Value {
    let v = serde_json::to_value(store::list_projects().unwrap()).unwrap();
    v.as_array().unwrap().iter().find(|p| p["id"] == e.pid).unwrap()["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn team_size_and_members_are_saved_lead_first() {
    let e = setup();
    let n = node(&e, "creative");
    assert_eq!(n["team"], 3);
    assert_eq!(n["members"], serde_json::json!(["a", "b", "c"]));
    // older node.json files without the fields read as a single session
    assert_eq!(node(&e, "dev")["team"], 0);
}

#[test]
fn team_size_is_limited_and_shrinking_drops_members() {
    let e = setup();
    assert!(store::set_team(e.pid.clone(), s("creative"), 0).is_err());
    assert!(store::set_team(e.pid.clone(), s("creative"), 5).is_err());
    store::set_team(e.pid.clone(), s("creative"), 2).unwrap();
    assert_eq!(node(&e, "creative")["members"], serde_json::json!(["a", "b"]));
}

#[test]
fn members_must_be_sessions_of_the_role_and_fit() {
    let e = setup();
    assert!(store::set_members(e.pid.clone(), s("creative"), vec![s("zzz")]).is_err());
    store::set_team(e.pid.clone(), s("creative"), 2).unwrap();
    assert!(store::set_members(e.pid.clone(), s("creative"), vec![s("a"), s("b"), s("c")]).is_err());
    // duplicates collapse
    store::set_members(e.pid.clone(), s("creative"), vec![s("b"), s("b"), s("a")]).unwrap();
    assert_eq!(node(&e, "creative")["members"], serde_json::json!(["b", "a"]));
}

#[test]
fn unlinking_or_moving_a_session_removes_it_from_the_team() {
    let e = setup();
    store::unlink_session(e.pid.clone(), s("creative"), s("b")).unwrap();
    assert_eq!(node(&e, "creative")["members"], serde_json::json!(["a", "c"]));
    store::link_session(e.pid.clone(), Some(s("dev")), None, s("c"), s("/tmp")).unwrap();
    assert_eq!(node(&e, "creative")["members"], serde_json::json!(["a"]));
}

#[test]
fn channel_posts_and_per_member_read_offsets() {
    let e = setup();
    let path = team_path(e.pid.clone(), s("creative")).unwrap();
    assert!(path.replace('\\', "/").ends_with(".sandbox/nodes/creative/TEAM.md"));
    append_team(e.pid.clone(), s("creative"), s("you"), s("Ideas please")).unwrap();
    let t = read_team(e.pid.clone(), s("creative")).unwrap();
    assert!(t.text.starts_with("## ") && t.text.contains("· from you\n\nIdeas please"));
    mark_team_read(e.pid.clone(), s("creative"), s("b"), t.size).unwrap();
    let st = list_teams().into_iter().find(|p| p.project_id == e.pid).unwrap();
    let team = &st.teams[0];
    assert_eq!(team.node_id, "creative");
    assert_eq!(team.size, t.size);
    assert_eq!(team.read.get("b"), Some(&t.size));
    assert_eq!(team.read.get("a"), None);
    // offsets never pass the end; non-members are refused; empty posts refused
    mark_team_read(e.pid.clone(), s("creative"), s("a"), 999_999).unwrap();
    assert_eq!(read_team(e.pid.clone(), s("creative")).unwrap().read["a"], t.size);
    assert!(mark_team_read(e.pid.clone(), s("creative"), s("nobody"), 1).is_err());
    assert!(append_team(e.pid.clone(), s("creative"), s("you"), s("  ")).is_err());
    // second post is separated by a blank line
    append_team(e.pid.clone(), s("creative"), s("you"), s("More")).unwrap();
    assert!(read_team(e.pid.clone(), s("creative")).unwrap().text.contains("Ideas please\n\n## "));
}

#[test]
fn unknown_roles_are_refused() {
    let e = setup();
    assert!(read_team(e.pid.clone(), s("../../etc")).is_err());
    assert!(team_path(e.pid.clone(), s("nope")).is_err());
}

#[test]
fn single_session_roles_are_not_listed_as_teams() {
    let e = setup();
    let st = list_teams().into_iter().find(|p| p.project_id == e.pid).unwrap();
    assert_eq!(st.teams.len(), 1);
}

#[test]
fn conversation_collects_handoffs_and_team_channels() {
    let e = setup();
    crate::handoff::append_handoff(e.pid.clone(), s("creative->dev"), s("you"), s("Build it")).unwrap();
    append_team(e.pid.clone(), s("creative"), s("Creative 2"), s("Idea: habit garden")).unwrap();
    let c = conversation(e.pid.clone()).unwrap();
    assert_eq!(c.links.len(), 1);
    assert_eq!(c.links[0].from, "creative");
    assert!(c.links[0].text.contains("Build it"));
    assert_eq!(c.links[0].delivered, 0);
    assert_eq!(c.teams.len(), 1);
    assert!(c.teams[0].text.contains("habit garden"));
}

#[test]
fn lead_model_is_validated_and_saved() {
    let e = setup();
    assert_eq!(node(&e, "creative")["leadModel"], serde_json::Value::Null);
    store::set_lead_model(e.pid.clone(), s("creative"), Some(s("opus"))).unwrap();
    assert_eq!(node(&e, "creative")["leadModel"], "opus");
    assert!(store::set_lead_model(e.pid.clone(), s("creative"), Some(s("inherit"))).is_err());
    assert!(store::set_lead_model(e.pid.clone(), s("creative"), Some(s("bad model;rm"))).is_err());
    store::set_lead_model(e.pid.clone(), s("creative"), None).unwrap();
    assert_eq!(node(&e, "creative")["leadModel"], serde_json::Value::Null);
}
