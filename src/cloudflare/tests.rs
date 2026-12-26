use super::*;
use serde_json::Value;
use std::cell::RefCell;

const ID: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Mock {
    calls: RefCell<Vec<(String, String, Option<Value>)>>,
    replies: RefCell<Vec<Value>>,
}

impl Mock {
    fn new(mut replies: Vec<Value>) -> Self {
        replies.reverse();
        Self {
            replies: RefCell::new(replies),
            ..Self::default()
        }
    }
}

impl Transport for Mock {
    fn send(&self, req: Request<'_>) -> Result<Vec<u8>> {
        self.calls.borrow_mut().push((
            req.method.into(),
            req.path.into(),
            req.body.map(|b| serde_json::from_slice(&b).unwrap()),
        ));
        let value = self.replies.borrow_mut().pop().expect("unexpected request");
        Ok(value.to_string().into_bytes())
    }
}

fn host() -> Host {
    "home.example.com".parse().unwrap()
}
fn ip() -> IpAddr {
    "1.1.1.1".parse().unwrap()
}

fn result(value: Value) -> Value {
    json!({"success":true, "result_info":{"total_count":value.as_array().unwrap().len()}, "result":value})
}

fn saved() -> Value {
    json!({"id":ID,"type":"A","content":ip(),"name":host().as_str()})
}

#[test]
fn resolves_an_exact_zone_and_requires_complete_results() {
    let api = Mock::new(vec![
        result(json!([])),
        result(json!([
        {"id":ID,"name":"example.com","status":"active"}])),
        result(json!([saved()])),
    ]);
    let id = find_zone(&api, &host()).unwrap();
    assert_eq!(id, ID);
    let items = records(&api, &id, &host()).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        api.calls.borrow()[0].1,
        "zones?name=home.example.com&per_page=5"
    );
    assert_eq!(
        api.calls.borrow()[2].1,
        format!("zones/{ID}/dns_records?name=home.example.com&per_page=100")
    );
    let mut partial = result(json!([saved()]));
    partial["result_info"]["total_count"] = json!(2);
    assert!(records(&Mock::new(vec![partial]), ID, &host()).is_err());
}

#[test]
fn patches_only_content_and_skips_unchanged_records() {
    let api = Mock::new(vec![json!({"success":true,"result":saved()})]);
    let patch = Change::Update {
        id: ID.into(),
        previous: "1.0.0.1".parse().unwrap(),
    };
    assert_eq!(apply(&api, ID, &host(), ip(), &patch).unwrap(), ID);
    apply(&api, ID, &host(), ip(), &Change::Keep(ID.into())).unwrap();
    assert_eq!(
        *api.calls.borrow(),
        [(
            "PATCH".into(),
            format!("zones/{ID}/dns_records/{ID}"),
            Some(json!({"content":"1.1.1.1"}))
        )]
    );
}

#[test]
fn verifies_the_server_response_after_creation() {
    let mut wrong = saved();
    wrong["content"] = json!("1.0.0.1");
    let api = Mock::new(vec![json!({"success":true,"result":wrong})]);
    assert!(apply(&api, ID, &host(), ip(), &Change::Create).is_err());
    let calls = api.calls.borrow();
    assert_eq!(calls[0].0, "POST");
    assert_eq!(
        calls[0].2,
        Some(json!({"type":"A","content":ip(),"name":"home.example.com","proxied":false,"ttl":1}))
    );
}

#[test]
fn discards_remote_error_messages_and_invalid_ids() {
    let api = Mock::new(vec![
        json!({"success":false,"errors":[{"message":"secret"}]}),
    ]);
    assert!(!records(&api, ID, &host()).unwrap_err().contains("secret"));
    assert!(records(&api, "invalid", &host()).is_err());
    assert!(
        apply(
            &api,
            ID,
            &host(),
            "127.0.0.1".parse().unwrap(),
            &Change::Create
        )
        .is_err()
    );
    assert_eq!(api.calls.borrow().len(), 1);
}
