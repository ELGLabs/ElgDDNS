use elgddns::dns::{Change, Host, Record, plan, publishable};

fn record(kind: &str, content: &str) -> Record {
    Record {
        id: "id".into(),
        kind: kind.into(),
        name: "home.example.com".into(),
        content: content.into(),
    }
}

#[test]
fn matches_whole_zone_labels_from_most_specific_to_least() {
    let host: Host = " App.FoO.Example.co.uk. ".parse().unwrap();
    assert_eq!(
        host.zones().collect::<Vec<_>>(),
        [
            "app.foo.example.co.uk",
            "foo.example.co.uk",
            "example.co.uk",
            "co.uk"
        ]
    );
    for invalid in [
        "",
        ".a.b",
        "localhost",
        "1.2.3.4",
        "x..com",
        "-x.io",
        "a-.io",
        "*.net",
        "a.dev..",
        "a.io?a=b",
        "a.io/b",
        "a\nb.com",
        "a:80",
        "https://example.org",
    ] {
        assert!(invalid.parse::<Host>().is_err(), "{invalid}");
    }
    assert!(format!("{}.com", "a".repeat(64)).parse::<Host>().is_err());
}

#[test]
fn rejects_non_public_or_special_use_addresses() {
    for denied in [
        "0.0.0.0",
        "127.0.0.1",
        "100.64.0.1",
        "100.127.255.255",
        "10.1.2.3",
        "172.31.255.255",
        "192.168.1.1",
        "192.0.2.1",
        "198.18.0.2",
        "169.254.2.1",
        "224.1.1.1",
        "255.255.255.255",
        "::ffff:1.1.1.1",
        "::",
        "::1",
        "fe80::1",
        "fc00::1",
        "ff02::1",
        "2001:db8::5",
        "3fff:fff::9",
    ] {
        assert!(!publishable(denied.parse().unwrap()), "{denied}");
    }
    for allowed in [
        "1.1.1.1",
        "100.128.1.1",
        "172.32.0.1",
        "2606:4700:4700::1111",
    ] {
        assert!(publishable(allowed.parse().unwrap()));
    }
}

#[test]
fn separates_address_families_and_compares_ipv6_numerically() {
    let host = "home.example.com".parse().unwrap();
    let v4 = "1.1.1.1".parse().unwrap();
    let v6 = "2606:4700:4700::1111".parse().unwrap();
    let records = [
        record("AAAA", "2606:4700:4700:0:0::1111"),
        record("A", "1.0.0.1"),
    ];
    assert_eq!(plan(&host, v4, &[], None), Ok(Change::Create));
    assert_eq!(
        plan(&host, v6, &records, Some("id")),
        Ok(Change::Keep("id".into()))
    );
    assert_eq!(
        plan(&host, v4, &records, Some("id")),
        Ok(Change::Update {
            id: "id".into(),
            previous: "1.0.0.1".parse().unwrap()
        })
    );
}

#[test]
fn refuses_to_guess_or_recreate_records_on_scheduled_runs() {
    let host = "home.example.com".parse().unwrap();
    let ip = "1.1.1.1".parse().unwrap();
    let a = || record("A", "1.0.0.1");
    assert!(plan(&host, ip, &[], Some("gone")).is_err());
    assert!(plan(&host, ip, &[a()], Some("different")).is_err());
    assert!(plan(&host, ip, &[a(), a()], None).is_err());
    assert!(plan(&host, ip, &[record("CNAME", "cdn.example.com")], None).is_err());
    assert!(plan(&host, ip, &[record("A", "::1")], None).is_err());
    let mut wrong = a();
    wrong.name = "other.example.com".into();
    assert!(plan(&host, ip, &[wrong], None).is_err());
}
