use super::*;

fn code(s: &str) -> Option<Code> {
    Some(Code { code: s.into(), until: Instant::now() + CODE_TTL, tries: 0 })
}

#[test]
fn a_pairing_code_works_once_and_survives_spaces_and_case() {
    let mut c = code("ABCD2345");
    assert!(try_code(&mut c, " abcd-2345 ").is_ok());
    assert!(try_code(&mut c, "ABCD2345").is_err(), "used up");
}

#[test]
fn guessing_codes_ends_quickly() {
    let mut c = code("ABCD2345");
    for _ in 0..CODE_TRIES {
        assert!(try_code(&mut c, "WRONG234").is_err());
    }
    assert!(try_code(&mut c, "ABCD2345").is_err(), "the right one no longer helps");
}

#[test]
fn an_old_code_is_refused() {
    let mut c = Some(Code { code: "ABCD2345".into(), until: Instant::now() - Duration::from_secs(1), tries: 0 });
    assert!(try_code(&mut c, "ABCD2345").is_err());
    assert!(c.is_none());
}

#[test]
fn codes_are_random_and_readable() {
    let a = new_code();
    assert_eq!(a.len(), 8);
    assert!(a.bytes().all(|b| CODE_CHARS.contains(&b)));
    assert_ne!(a, new_code());
}

#[test]
fn a_phone_is_known_by_its_own_key_only() {
    let d = |id: &str, t: &str| Device { id: id.into(), hash: hash(t), ..Default::default() };
    let list = vec![d("a", "one"), d("b", "two")];
    assert_eq!(device_of(&list, "x=1; yeacrew_dev=b.two").unwrap().id, "b");
    assert_eq!(device_of(&list, "orca_dev=b.two").unwrap().id, "b"); // paired before the new name
    for bad in ["", "yeacrew_dev=b", "yeacrew_dev=b.one", "yeacrew_dev=c.two", "yeacrew_dev=b.", &format!("yeacrew_dev=b.{}", hash("two"))] {
        assert!(device_of(&list, bad).is_none(), "{bad}");
    }
}

#[test]
fn only_our_own_addresses_are_answered() {
    for ok in ["localhost:4747", "127.0.0.1:4747", "laptop.tail1234.ts.net:4747", "Laptop.Tail1234.ts.net"] {
        assert!(host_ok(ok), "{ok}");
    }
    for bad in ["evil.com", "evil.com:4747", "127.0.0.1.evil.com", "ts.net", ".ts.net", "localhost.evil.com:4747", "192.168.1.5:4747", ""] {
        assert!(!host_ok(bad), "{bad}");
    }
}

#[test]
fn messages_only_from_our_own_page() {
    let h = |o: Option<&str>| {
        let mut m = HeaderMap::new();
        m.insert(header::HOST, "laptop.t.ts.net:4747".parse().unwrap());
        if let Some(o) = o {
            m.insert(header::ORIGIN, o.parse().unwrap());
        }
        m
    };
    assert!(origin_ok(&h(Some("https://laptop.t.ts.net:4747"))));
    for bad in [None, Some("https://evil.com"), Some("null"), Some("https://laptop.t.ts.net"), Some("https://laptop.t.ts.net:4747.evil.com")] {
        assert!(!origin_ok(&h(bad)), "{bad:?}");
    }
}

#[test]
fn settings_survive_and_a_broken_file_is_not_overwritten() {
    let t = tempfile::TempDir::new().unwrap();
    TEST_DIR.with(|d| *d.borrow_mut() = Some(t.path().into()));
    assert!(!load().enabled);
    update(|c| c.enabled = true).unwrap();
    assert!(load().enabled);
    std::fs::write(t.path().join("remote.json"), "{ half").unwrap();
    assert!(update(|c| c.enabled = false).is_err());
    assert_eq!(std::fs::read_to_string(t.path().join("remote.json")).unwrap(), "{ half");
}
