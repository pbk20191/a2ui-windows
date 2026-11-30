use serde_json::{json, Value};

use crate::eval::{eval, eval_string, Scope};
use crate::{pointer, ActionEffect, Change, Document};

#[test]
fn spec_examples_apply_cleanly() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/a2ui-1.0/examples");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let example: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut document = Document::new();
        // The examples use only what the basic catalog declares (some stream children after
        // their parents, which only strict tree checks refuse).
        let mut strict = Document::new();
        strict.set_strict(true);
        for message in example["messages"].as_array().unwrap() {
            let outcome = document.apply_json(&message.to_string()).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            assert!(outcome.outbound.is_empty(), "{path:?}: {:?}", outcome.outbound);
            let outcome = strict.apply_json(&message.to_string()).unwrap();
            assert!(!outcome.outbound.iter().any(|m| m.contains("VALIDATION_FAILED")), "{path:?}: {:?}", outcome.outbound);
        }
        for id in document.surface_ids() {
            assert!(document.surface(id).unwrap().root().is_some(), "{path:?}: no root");
        }
        count += 1;
    }
    assert!(count > 40);
}

#[test]
fn data_model_set_and_remove() {
    let mut data = json!({});
    pointer::set(&mut data, "/user/name", json!("Kim")).unwrap();
    pointer::set(&mut data, "/items/1", json!("b")).unwrap();
    assert_eq!(data, json!({ "user": { "name": "Kim" }, "items": [null, "b"] }));
    pointer::set(&mut data, "/user/name", Value::Null).unwrap();
    assert_eq!(data["user"], json!({}));
    pointer::set(&mut data, "/", json!({ "a": 1 })).unwrap();
    assert_eq!(data, json!({ "a": 1 }));
}

#[test]
fn bindings_and_format_string() {
    let data = json!({ "items": [{ "name": "Tea", "price": 1234.5 }], "count": 2 });
    let scope = Scope::new(&data, "/items/0", Some(0));
    assert_eq!(eval(&json!({ "@path": "name" }), &scope), json!("Tea"));
    assert_eq!(eval(&json!({ "@path": "/count" }), &scope), json!(2));
    let text = json!({ "@call": "formatString", "args": {
        "value": "${name}: ${formatCurrency(value: ${price}, currency: 'USD')} (#${@index(offset: 1)}) \\${x}"
    }});
    assert_eq!(eval_string(&text, &scope), "Tea: $1,234.50 (#1) ${x}");
    // A recording scope lists the data paths the expression read.
    let reads = std::cell::RefCell::new(Vec::new());
    eval_string(&text, &scope.recording(&reads));
    assert_eq!(reads.into_inner(), ["/items/0/name", "/items/0/price"]);
    let date = json!({ "@call": "formatDate", "args": { "value": "2026-11-25T09:05:00Z", "format": "EEEE, MMM d, h:mm a" } });
    assert_eq!(eval_string(&date, &Scope::root(&data)), "Wednesday, Nov 25, 9:05 AM");
}

#[test]
fn action_resolves_context_and_respects_checks() {
    let mut document = Document::new();
    let messages = [
        json!({ "version": "1.0", "createSurface": { "surfaceId": "s", "dataModel": { "email": "" } } }),
        json!({ "version": "1.0", "updateComponents": { "surfaceId": "s", "components": [
            { "id": "root", "component": "Button", "child": "label",
              "@checks": [{ "condition": { "@call": "email", "args": { "value": { "@path": "/email" } } } }],
              "action": { "event": { "name": "submit", "context": { "email": { "@path": "/email" }, "kind": "x" } } } },
            { "id": "label", "component": "Text", "text": "Send" }
        ]}}),
    ];
    for m in &messages {
        document.apply_json(&m.to_string()).unwrap();
    }
    assert_eq!(document.activate("s", "root", "", None), ActionEffect::None);

    let outcome = document.write("s", "/email", json!("a@b.co"));
    assert_eq!(outcome.changes, vec![Change::DataUpdated("s".into(), "/email".into())]);
    let ActionEffect::Send(sent) = document.activate("s", "root", "", None) else { panic!("no action") };
    assert_eq!(sent.len(), 1);
    let sent: Value = serde_json::from_str(&sent[0]).unwrap();
    assert_eq!(sent["action"]["name"], "submit");
    assert_eq!(sent["action"]["context"], json!({ "email": "a@b.co", "kind": "x" }));
    assert_eq!(sent["action"]["sourceComponentId"], "root");
}

#[test]
fn protocol_errors_become_error_messages() {
    let mut document = Document::new();
    let create = json!({ "version": "1.0", "createSurface": { "surfaceId": "s" } }).to_string();
    document.apply_json(&create).unwrap();
    let again = document.apply_json(&create).unwrap();
    assert!(again.outbound[0].contains("INTEGRITY_ERROR"));
    assert!(document.apply_json(r#"{"version":"0.9","deleteSurface":{"surfaceId":"s"}}"#).is_err());
}

#[test]
fn added_catalogs_serve_later_surfaces() {
    let mut document = Document::new();
    let gauge = json!({ "catalogId": "acme", "components": { "Gauge": { "type": "object", "properties": { "value": { "type": "number" } } } } });
    let create = |id: &str, catalog: &str| json!({ "version": "1.0", "createSurface": { "surfaceId": id, "catalogId": catalog } }).to_string();
    let update = |id: &str, value: Value| {
        json!({ "version": "1.0", "updateComponents": { "surfaceId": id, "components": [
            { "id": "root", "component": "Gauge", "@catalogId": "acme", "value": value }
        ]}}).to_string()
    };
    document.apply_json(&create("early", crate::protocol::BASIC_CATALOG_ID)).unwrap();
    assert!(document.apply_json(&create("late", "acme")).unwrap().outbound[0].contains("CATALOG_NOT_FOUND"));
    assert_eq!(document.add_catalog(gauge.clone()), Ok("acme".into()));
    assert!(document.add_catalog(gauge).is_err());
    assert!(document.apply_json(&create("late", "acme")).unwrap().outbound.is_empty());
    assert!(document.apply_json(&update("late", json!(42))).unwrap().outbound.is_empty());
    assert!(document.apply_json(&update("late", json!("x"))).unwrap().outbound[0].contains("/components/0/value"));
    // A surface keeps the catalogs it was created with.
    assert!(document.apply_json(&update("early", json!(42))).unwrap().outbound[0].contains("CATALOG_NOT_FOUND"));
}
