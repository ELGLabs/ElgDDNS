use super::*;
use serde_json::{Value, json};
use std::fs;

const COM: &str = "0123456789abcdef0123456789abcdef";
const NET: &str = "11111111111111111111111111111111";
const ORG: &str = "22222222222222222222222222222222";
const HOSTS: &[(&str, &str, &str, &str)] = &[
    ("home.example.com", COM, COM, "record.json"),
    (
        "example.com",
        COM,
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "apex.json",
    ),
    (
        "nas.example.com",
        COM,
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "nas.json",
    ),
    // Reuse the home record ID in another zone to exercise cache scoping.
    ("example.net", NET, COM, "net.json"),
    (
        "vpn.example.org",
        ORG,
        "cccccccccccccccccccccccccccccccc",
        "vpn.json",
    ),
];

impl Transport for Https<'_> {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        let dir = std::env::home_dir().unwrap();
        let alt = match self.token.0.as_str() {
            "fixture_testing_local_only" => false,
            "fixture_second_account_only" => true,
            _ => panic!("unexpected fixture token"),
        };
        let result = if let Some(path) = req.path.strip_prefix("zones?name=") {
            assert_eq!(req.method, "GET");
            let zone = path.strip_suffix("&per_page=5").unwrap();
            match zone {
                "example.com" | "example.net" | "example.org" if (zone == "example.org") == alt => {
                    let id = match zone {
                        "example.com" => COM,
                        "example.org" => ORG,
                        _ => NET,
                    };
                    json!([{"id":id,"name":zone,"status":"active"}])
                }
                _ => json!([]),
            }
        } else {
            let data: Option<Value> = req.body.map(|body| serde_json::from_slice(&body).unwrap());
            let &(host, zone, id, file) = HOSTS
                .iter()
                .find(|&&(name, zone, id, _)| {
                    let path = format!("zones/{zone}/dns_records");
                    match req.method {
                        "GET" => req.path == format!("{path}?name={name}&per_page=100"),
                        "PATCH" => req.path == format!("{path}/{id}"),
                        "POST" => req.path == path && data.as_ref().unwrap()["name"] == name,
                        _ => false,
                    }
                })
                .expect("unexpected name, record ID, zone or operation");
            assert_eq!(alt, zone == ORG, "wrong token for host");
            let filename = dir.join(file);
            if dir.join(format!("fail-{file}")).exists() {
                return Err("Simulated Cloudflare failure.");
            }
            match req.method {
                "GET" if filename.exists() => {
                    let item: Value = serde_json::from_slice(&fs::read(filename).unwrap()).unwrap();
                    let mut records = vec![item];
                    if host == "home.example.com" && dir.join("ipv6-record").exists() {
                        records.push(json!({"id":"dddddddddddddddddddddddddddddddd","name":host,
                            "type":"AAAA","content":"2606:4700:4700::1111"}));
                    }
                    json!(records)
                }
                "GET" => json!([]),
                "POST" | "PATCH" => {
                    if dir.join(format!("reject-{file}")).exists() {
                        return Err("Simulated Cloudflare write failure.");
                    }
                    let data = data.unwrap();
                    let saved = json!({"name":host,"id":id,"type":"A","content":data["content"]});
                    assert_eq!(req.method == "PATCH", filename.exists());
                    fs::write(filename, saved.to_string()).unwrap();
                    saved
                }
                _ => unreachable!(),
            }
        };
        Ok(json!({"success":true,"result":result,"result_info":{"total_count":result.as_array().map_or(1,|r|r.len())}}).to_string().into_bytes())
    }
}

pub(super) fn trace(family: Family) -> Result<Vec<u8>> {
    use std::io::Write;
    let home = std::env::home_dir().unwrap();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join("lookups"))
        .unwrap();
    writeln!(log, "{family}").unwrap();
    if family == Family::V6 {
        if home.join("v6-online").exists() {
            return Ok(b"ip=2606:4700:4700::1111\n".to_vec());
        }
        return Err("offline");
    }
    if home.join("slow").exists() {
        std::thread::sleep(std::time::Duration::from_millis(650));
    }
    let ip = fs::read_to_string(home.join("ip")).unwrap();
    Ok(format!("ip={ip}\n").into_bytes())
}
