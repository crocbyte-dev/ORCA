use super::*;

#[test]
fn only_the_right_password_opens_the_vault() {
    let v = seal("correct horse battery", "s3cret sudo").unwrap();
    assert_eq!(unseal(&v, "correct horse battery").unwrap().as_str(), "s3cret sudo");
    assert!(unseal(&v, "correct horse batterY").is_none());
    assert!(unseal(&v, "").is_none());
    let stored = serde_json::to_string(&v).unwrap();
    assert!(!stored.contains("s3cret") && !stored.contains("horse"));
    let mut broken = v.clone();
    broken.data = B64.encode([0u8; 40]);
    assert!(unseal(&broken, "correct horse battery").is_none(), "tampering is noticed");
    assert_ne!(seal("correct horse battery", "s3cret sudo").unwrap().data, v.data, "never the same twice");
}

#[test]
fn an_empty_secret_still_checks_the_password() {
    let v = seal("only on windows", "").unwrap();
    assert!(unseal(&v, "only on windows").is_some());
    assert!(unseal(&v, "wrong").is_none());
}

#[test]
fn wrong_passwords_slow_down_then_lock() {
    let mut g = Guard::default();
    let mut now = 1_000_000;
    assert!(g.begin(now).is_ok() && g.begin(now).is_ok() && g.begin(now).is_ok());
    assert!(g.begin(now).is_err(), "after three: wait");
    let mut last = 0;
    while !g.locked() {
        let wait = g.until - now;
        assert!(wait >= last, "the wait only grows");
        last = wait;
        now = g.until;
        g.begin(now).unwrap();
    }
    assert_eq!(g.fails, MAX_TRIES);
    assert!(g.begin(now + 10 * 365 * 86_400_000).is_err(), "time does not lift the lock");
}

#[test]
fn weak_passwords_are_refused() {
    assert!(password_ok("short", "").is_err());
    assert!(password_ok("my sudo password", "my sudo password").is_err());
    assert!(password_ok("four small green boats", "hunter2").is_ok());
}

#[test]
fn a_phone_without_a_visit_stays_inside_the_projects() {
    let t = tempfile::TempDir::new().unwrap();
    let root = t.path().join("proj");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(t.path().join("proj-secret")).unwrap();
    std::fs::write(t.path().join("outside.txt"), "x").unwrap();
    let roots = vec![std::fs::canonicalize(&root).unwrap()];
    let ok = |p: PathBuf| real(&p.to_string_lossy()).is_ok_and(|r| inside(&r, &roots));
    assert!(ok(root.clone()));
    assert!(ok(root.join("src")));
    assert!(ok(root.join("src/new.txt")), "a new file");
    assert!(!ok(root.join("../outside.txt")));
    assert!(!ok(root.join("src/../../outside.txt")));
    assert!(!ok(t.path().join("proj-secret")), "same beginning, other folder");
    assert!(!ok(t.path().to_path_buf()));
    assert!(real("relative/path").is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(t.path(), root.join("link")).unwrap();
        assert!(!ok(root.join("link/outside.txt")), "links are followed before checking");
        std::os::unix::fs::symlink(t.path().join("not-there-yet"), root.join("dangling")).unwrap();
        assert!(!ok(root.join("dangling")), "a link to nothing is not a new file");
    }
}

#[test]
fn saving_keeps_a_copy_and_refuses_a_changed_file() {
    let t = tempfile::TempDir::new().unwrap();
    let (f, b) = (t.path().join("app.conf"), t.path().join("backups"));
    write_own(&f, b"one", "", &b).unwrap();
    assert!(!b.exists(), "nothing to keep for a new file");
    assert!(write_own(&f, b"new again", "", &b).is_err(), "a new file never replaces one that is there");
    write_own(&f, b"two", &digest(b"one"), &b).unwrap();
    assert_eq!(std::fs::read(&f).unwrap(), b"two");
    let kept: Vec<_> = std::fs::read_dir(&b).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read(kept[0].path()).unwrap(), b"one");
    let e = write_own(&f, b"three", &digest(b"one"), &b).unwrap_err();
    assert_eq!(e.to_string(), CHANGED);
    assert_eq!(std::fs::read(&f).unwrap(), b"two");
    assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 2, "no leftovers");
}

#[test]
fn a_root_listing_is_read_back_whole() {
    let out = b"d\td\t4096\t1700000000.5\tetc\0l\td\t7\t1700000001.0\tbin\0f\tf\t12\t1700000002.0\ta\tb\nc.txt\0";
    let v = parse_find(out);
    assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["bin", "etc", "a\tb\nc.txt"]);
    assert!(v[0].dir && v[0].link);
    assert_eq!((v[2].size, v[1].time), (12, 1_700_000_000_500));
}

#[test]
fn the_log_keeps_one_line_per_event() {
    let t = tempfile::TempDir::new().unwrap();
    crate::remote::TEST_DIR.with(|d| *d.borrow_mut() = Some(t.path().into()));
    log("phone\nfake  line");
    let s = std::fs::read_to_string(t.path().join("admin.log")).unwrap();
    assert_eq!(s.lines().count(), 1);
}

#[test]
fn half_a_question_is_kept_back_and_nothing_else() {
    let q = "[yeacrew:abc]";
    assert_eq!(half("hello [yeacrew", q), 8);
    assert_eq!(half("root@laptop:~# ", q), 0, "a shell prompt shows at once");
    assert_eq!(half("é[", q), 1);
    assert_eq!(half("", q), 0);
}
