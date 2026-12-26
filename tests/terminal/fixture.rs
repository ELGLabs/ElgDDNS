use super::*;
use serde_json::json;
use std::fs;

impl Transport for Https<'_> {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        assert_eq!(self.token.0.as_str(), "fixture_testing_local_only");
        let dir = std::env::home_dir().unwrap();
        let id = "0123456789abcdef0123456789abcdef";
        let host = "home.example.com";
        let filename = dir.join("record.json");
        let result = match req.method {
            "GET" if req.path.starts_with("zones?name=home.example.com&") => json!([]),
            "GET" if req.path.starts_with("zones?name=example.com&") => {
                json!([{"id":id,"name":"example.com","status":"active"}])
            }
            "GET" if req.path.contains("/dns_records?name=home.example.com&") => {
                if filename.exists() {
                    let item: serde_json::Value =
                        serde_json::from_slice(&fs::read(filename).unwrap()).unwrap();
                    json!([item])
                } else {
                    json!([])
                }
            }
            "POST" | "PATCH" => {
                let data: serde_json::Value = serde_json::from_slice(&req.body.unwrap()).unwrap();
                let saved = json!({"name":host,"id":id,"type":"A","content":data["content"]});
                if req.method == "POST" {
                    assert!(!filename.exists());
                } else {
                    assert!(filename.exists());
                }
                fs::write(filename, saved.to_string()).unwrap();
                saved
            }
            _ => panic!("unrecognized fixture request"),
        };
        Ok(json!({"success":true,"result":result,"result_info":{"total_count":result.as_array().map_or(1,|r|r.len())}}).to_string().into_bytes())
    }
}

pub(super) fn trace(family: Family) -> Result<Vec<u8>> {
    if family == Family::V6 {
        return Err("offline");
    }
    let home = std::env::home_dir().unwrap();
    if home.join("slow").exists() {
        std::thread::sleep(std::time::Duration::from_millis(650));
    }
    let ip = fs::read_to_string(home.join("ip")).unwrap();
    Ok(format!("ip={ip}\n").into_bytes())
}
