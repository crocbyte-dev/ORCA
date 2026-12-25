use super::*;

fn linux() -> Machine {
    Machine { os: "linux".into(), hub: "/media/me/DATA/Yeacrew-chats".into(), home: "/home/me".into(), drives: BTreeMap::new() }
}
fn windows() -> Machine {
    let drives = [("E", "DATA"), ("D", "Files")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    Machine { os: "windows".into(), hub: "E:\\Yeacrew-chats".into(), home: "C:\\Users\\Me".into(), drives }
}
fn no(_: &str) -> Vec<String> {
    vec![]
}

#[test]
fn the_shared_folder_tells_how_the_drive_is_called() {
    let c = candidates("/media/me/DATA/lab/app", &windows(), &[linux()], &no);
    assert_eq!(c, ["E:\\lab\\app"]);
    let c = candidates("E:\\lab\\app", &linux(), &[windows()], &no);
    assert_eq!(c, ["/media/me/DATA/lab/app"]);
    assert_eq!(candidates("/media/me/DATA", &windows(), &[linux()], &no), ["E:\\"], "the drive itself");
    assert!(candidates("/media/me/DATA2/x", &windows(), &[linux()], &no).is_empty(), "look-alike drive");
}

#[test]
fn drives_are_found_by_label_even_without_a_shared_folder() {
    let mut me = windows();
    me.hub.clear();
    let mount = |l: &str| if l == "Files" { vec!["D:\\".to_string()] } else { vec![] };
    for p in ["/media/me/Files/a/b", "/run/media/me/Files/a/b", "/mnt/Files/a/b"] {
        assert_eq!(candidates(p, &me, &[], &mount), ["D:\\a\\b"], "{p}");
    }
    let mount = |l: &str| if l == "Files" { vec!["/media/me/Files".to_string()] } else { vec![] };
    assert_eq!(candidates("d:\\a", &linux(), &[windows()], &mount), ["/media/me/Files/a"]);
}

#[test]
fn home_folders_match_each_other() {
    assert_eq!(candidates("/home/me/notes", &windows(), &[linux()], &no), ["C:\\Users\\Me\\notes"]);
    assert_eq!(candidates("C:\\users\\me", &linux(), &[windows()], &no), ["/home/me"], "Windows ignores case");
    assert!(candidates("/opt/x", &windows(), &[linux()], &no).is_empty());
}

#[test]
fn own_paths_are_left_alone_and_missing_foreign_ones_fall_back() {
    let (own, foreign) = if cfg!(windows) { ("C:\\nope", "/nope/x") } else { ("/nope", "Q:\\nope\\x") };
    assert_eq!(localize(own).as_deref(), Some(own));
    assert!(launch_dir(own).is_err());
    assert_eq!(localize(foreign), None);
    assert_eq!(launch_dir(foreign).unwrap(), dirs::home_dir().unwrap().to_string_lossy());
}

#[test]
fn folders_inside_a_project_follow_the_project() {
    let t = tempfile::TempDir::new().unwrap();
    let root = t.path().join("app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let root = root.to_string_lossy().into_owned();
    let (a, b) = if cfg!(windows) { ("/gone/app/src", "/gone/app/none") } else { ("Q:\\gone\\app\\src", "Q:\\gone\\app\\none") };
    assert_eq!(PathBuf::from(localize_in_project(a, &root)), Path::new(&root).join("src"));
    assert_eq!(localize_in_project(b, &root), root);
}

#[test]
fn mangle_matches_claude_code() {
    assert_eq!(mangle("E:\\05_NexusLab\\agentic-sandbox"), "E--05-NexusLab-agentic-sandbox");
    assert_eq!(mangle("/home/me/a b"), "-home-me-a-b");
}
