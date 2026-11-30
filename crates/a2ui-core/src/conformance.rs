//! Upstream A2UI conformance cases (`spec/a2ui-1.0/conformance`, converted from the YAML suites
//! in `conformance/core`) that map onto this crate directly.

use std::cell::RefCell;

use serde_json::{json, Map, Value};

use crate::eval::Scope;

fn suite(name: &str) -> Vec<Value> {
    let path = format!("{}/../../spec/a2ui-1.0/conformance/{name}.json", env!("CARGO_MANIFEST_DIR"));
    // The YAML holds NaN and infinities (which JSON cannot): read them as strings.
    let text = std::fs::read_to_string(&path).unwrap().replace(": NaN", ": \"NaN\"").replace(": Infinity", ": \"Infinity\"");
    serde_json::from_str(&text).unwrap()
}

/// `expect` matches `actual`: objects by the keys `expect` names, and a boolean against a
/// validation result's `valid` (the protocol coerces between the two).
fn matches(expect: &Value, actual: &Value) -> bool {
    match (expect, actual) {
        (Value::Bool(b), Value::Object(map)) => map.get("valid") == Some(&Value::Bool(*b)),
        (Value::Object(e), Value::Object(a)) => e.iter().all(|(k, v)| a.get(k).is_some_and(|a| matches(v, a))),
        _ => expect == actual,
    }
}

/// `evaluate_function` cases without a surface: the function called directly with `args`.
#[test]
fn evaluate_function() {
    let mut failures = Vec::new();
    let mut count = 0;
    for case in suite("functions") {
        if case["action"] != "evaluate_function" || case.get("surface").is_some() {
            continue;
        }
        count += 1;
        let name = case["name"].as_str().unwrap();
        let args = case["args"].as_object().cloned().unwrap_or_else(Map::new);
        let data = json!({});
        let errors = RefCell::new(Vec::new());
        // Called directly, as from an action (user activation present).
        let scope = Scope::root(&data).reporting(&errors).activated();
        let call = json!({ "@call": case["function"], "args": args });
        let result = crate::eval::eval(&call, &scope);
        let errors = errors.into_inner();
        let ok = match (case.get("expect"), case.get("expectError")) {
            (Some(expect), _) => errors.is_empty() && matches(expect, &result),
            (None, Some(expect)) => errors.first().is_some_and(|e| {
                expect.get("message").and_then(Value::as_str).is_none_or(|m| e.message.contains(m))
            }),
            _ => unreachable!(),
        };
        if !ok {
            let expected = case.get("expect").unwrap_or(&case["expectError"]);
            failures.push(format!("{name}: got {result} {errors:?}, expected {expected}"));
        }
    }
    assert!(count > 90);
    assert!(failures.is_empty(), "{} of {count} cases failed:
{}", failures.len(), failures.join("
"));
}

/// `data_model` cases: `get`/`set`/`delete` steps on one data model (change notifications and
/// observer bookkeeping are SDK details and are not checked).
#[test]
fn data_model() {
    let mut failures = Vec::new();
    for case in suite("data_model") {
        let name = case["name"].as_str().unwrap();
        let mut data = case.get("initial").cloned().unwrap_or_else(|| json!({}));
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let path = step["path"].as_str().unwrap_or("/");
            let fail = |what: String| format!("{name} step {i}: {what}");
            match step["op"].as_str().unwrap() {
                "get" => {
                    let value = crate::pointer::get(&data, path).filter(|v| !v.is_null());
                    let ok = if let Some(expect) = step.get("expect") {
                        value == Some(expect)
                    } else if step.get("expect_absent").is_some() || step.get("expect_error").is_some() {
                        value.is_none()
                    } else if let Some(kind) = step.get("expect_type").and_then(Value::as_str) {
                        matches!((kind, value), ("object", Some(Value::Object(_))) | ("list", Some(Value::Array(_))))
                    } else {
                        true
                    };
                    if !ok {
                        failures.push(fail(format!("get {path} = {value:?}")));
                    }
                }
                op @ ("set" | "delete") => {
                    let value = if op == "set" { step["value"].clone() } else { Value::Null };
                    let result = crate::pointer::set(&mut data, path, value);
                    let ok = match (step.get("expect_error"), &result) {
                        (Some(expect), Err(e)) => expect.get("message").and_then(Value::as_str).is_none_or(|m| e.0.contains(m)),
                        (None, Ok(_)) => true,
                        _ => false,
                    };
                    if !ok {
                        failures.push(fail(format!("{op} {path} -> {result:?}")));
                    }
                }
                _ => {}
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `resolve_path` cases (`data_context`).
#[test]
fn resolve_path() {
    for case in suite("data_context") {
        let args = &case["args"];
        let scope = args.get("contextPath").and_then(Value::as_str).unwrap_or("/");
        let resolved = crate::pointer::resolve(scope, args["path"].as_str().unwrap());
        assert_eq!(resolved, case["expect"].as_str().unwrap(), "{}", case["name"]);
    }
}

/// The protocol error code a conformance error category is reported with.
fn error_code(category: &str) -> &str {
    match category {
        "DataError" => "DATA_ERROR",
        "ExpressionError" => "EXPRESSION_ERROR",
        "ValidationError" => "VALIDATION_FAILED",
        "IntegrityError" => "INTEGRITY_ERROR",
        "CatalogError" => "CATALOG_NOT_FOUND",
        "RecursionError" => "RECURSION_LIMIT_EXCEEDED",
        other => other,
    }
}

/// An `expectError` is met by one of the `error` envelopes sent to the agent: the expected
/// `rendererError` fields (or the category's code), with the expected message as a substring.
fn error_matches(expect: &Value, sent: &[Value]) -> bool {
    let wanted = expect.get("rendererError").and_then(|r| r.get("error")).cloned().unwrap_or_else(|| {
        let code = expect.get("code").and_then(Value::as_str).unwrap_or(error_code(expect["category"].as_str().unwrap_or_default()));
        let mut error = json!({ "code": code });
        if let Some(message) = expect.get("message") {
            error["message"] = message.clone();
        }
        error
    });
    sent.iter().filter_map(|m| m.get("error")).any(|error| {
        wanted.as_object().unwrap().iter().all(|(key, value)| match (key.as_str(), value, error.get(key)) {
            ("message", Value::String(part), Some(Value::String(text))) => text.contains(part.as_str()),
            (_, value, actual) => actual == Some(value),
        })
    })
}

/// `validate` cases built from message payloads whose expectations this crate can check: the
/// errors sent to the agent and the final data models.
fn validate(suite_name: &str) -> Vec<String> {
    let mut failures = Vec::new();
    for case in suite(suite_name) {
        if case["action"] != "validate" && case["action"] != "process_messages" {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        let mut document = crate::Document::new();
        let config = case.get("validationConfig");
        let no_orphans = config.and_then(|c| c.get("allowOrphanComponents")) == Some(&Value::Bool(false));
        document.set_strict(case.get("strictMode") == Some(&Value::Bool(true)) || no_orphans);
        // The case's custom catalog (some wrap it in `catalogSchema`).
        if let Some(catalog) = case.get("catalog").map(|c| c.get("catalogSchema").unwrap_or(c))
            && catalog.get("catalogId").is_some()
            && let Err(e) = document.add_catalog(catalog.clone())
        {
            failures.push(format!("{name}: catalog refused: {e}"));
            continue;
        }
        let steps = case.get("steps").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![case.clone()]);
        let mut all = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            let mut sent = Vec::new();
            for message in step.get("payload").or(step.get("messages")).and_then(Value::as_array).unwrap() {
                // The harness registers the basic catalog as "basic".
                let mut message = message.clone();
                if let Some(catalog) = message.pointer_mut("/createSurface/catalogId")
                    && catalog == "basic"
                {
                    *catalog = json!(crate::protocol::BASIC_CATALOG_ID);
                }
                match document.apply_json(&message.to_string()) {
                    Ok(outcome) => sent.extend(outcome.outbound),
                    Err(e) => sent.push(e.envelope),
                }
            }
            let sent: Vec<Value> = sent.iter().map(|m| serde_json::from_str(m).unwrap()).collect();
            if let Some(expect) = step.get("expectError").filter(|_| case.get("steps").is_some()) {
                if !error_matches(expect, &sent) {
                    failures.push(format!("{name} step {i}: expected {expect}, sent {sent:?}"));
                }
            } else if case.get("expectError").is_none() && !sent.is_empty() {
                failures.push(format!("{name} step {i}: unexpected {sent:?}"));
            }
            all.extend(sent);
        }
        if let Some(expect) = case.get("expectError").filter(|e| e.is_object())
            && !error_matches(expect, &all)
        {
            failures.push(format!("{name}: expected {expect}, sent {all:?}"));
        }
        if let Some(surfaces) = case.get("expect").and_then(|e| e.get("surfaces")).and_then(Value::as_object) {
            for (id, expect) in surfaces {
                if let Some(model) = expect.get("dataModel")
                    && document.data_model(id) != Some(model)
                {
                    failures.push(format!("{name}: {id} data model {:?}", document.data_model(id)));
                }
            }
        }
    }
    failures
}

#[test]
fn data_deletion_and_pointers() {
    let failures: Vec<String> = ["data_deletion", "data_model_pointers"].into_iter().flat_map(validate).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Errors reported to the agent for malformed or inconsistent messages. Cases that need what the
/// renderer does not do yet are listed with the reason, so the test notices when one starts or
/// stops passing.
#[test]
fn error_responses() {
    const NOT_YET: &[&str] = &[
        // A v0.9 message (version check, not theme validation).
        "test_error_response_create_surface_invalid_theme_property",
    ];
    let failures = validate("error_responses");
    let unexpected: Vec<&String> = failures.iter().filter(|f| !NOT_YET.iter().any(|n| f.starts_with(n))).collect();
    let fixed: Vec<&&str> = NOT_YET.iter().filter(|n| !failures.iter().any(|f| f.starts_with(**n))).collect();
    assert!(unexpected.is_empty() && fixed.is_empty(), "failing: {unexpected:#?}
now passing: {fixed:?}");
}

/// `get_renderer_data_model` cases for v1.0 surfaces: only surfaces created with
/// `sendDataModel: true`, keyed by id.
#[test]
fn renderer_data_model() {
    let mut count = 0;
    for case in suite("message_processor_v1_0") {
        if case["action"] != "get_renderer_data_model" || case["args"]["version"] != "1.0" {
            continue;
        }
        count += 1;
        let mut document = crate::Document::new();
        for message in case["messages"].as_array().unwrap() {
            document.apply_json(&message.to_string()).unwrap();
        }
        assert_eq!(document.renderer_data_model().as_ref(), case.get("expect"), "{}", case["name"]);
    }
    assert!(count > 0);
    // Surfaces without the flag are left out.
    let mut document = crate::Document::new();
    let basic = crate::protocol::BASIC_CATALOG_ID;
    for (id, send) in [("a", true), ("b", false)] {
        let create = json!({ "version": "1.0", "createSurface": { "surfaceId": id, "catalogId": basic, "sendDataModel": send, "dataModel": { "n": 1 } } });
        document.apply_json(&create.to_string()).unwrap();
    }
    assert_eq!(document.renderer_data_model(), Some(json!({ "version": "1.0", "surfaces": { "a": { "n": 1 } } })));
}

/// `route_agent_function` cases: calls to functions the renderer does not implement go to the
/// agent. The case's catalogs are added to the document; a binding is evaluated again after every step that can change it, and reports an error only
/// when it did not report the same one last time (as the renderer, which reports each error
/// once).
#[test]
fn agent_function_routing() {
    const NOT_YET: &[&str] = &[
        // Arguments of local functions checked against the catalog before they run.
        "test_agent_routing_refused_call_in_action_is_expression_error",
        // v0.9 surfaces.
        "test_agent_routing_pre_v1_surface_is_not_routed",
        // NaN and infinities have no JSON form, so a message cannot carry them.
        "test_agent_routing_non_json_argument_fails_locally",
    ];
    let mut failures = Vec::new();
    for case in suite("agent_function_routing") {
        let name = case["name"].as_str().unwrap().to_string();
        if let Err(failure) = route_case(&case) {
            failures.push(format!("{name}: {failure}"));
        }
    }
    let unexpected: Vec<&String> = failures.iter().filter(|f| !NOT_YET.iter().any(|n| f.starts_with(n))).collect();
    let fixed: Vec<&&str> = NOT_YET.iter().filter(|n| !failures.iter().any(|f| f.starts_with(**n))).collect();
    assert!(unexpected.is_empty() && fixed.is_empty(), "failing: {unexpected:#?}\nnow passing: {fixed:?}");
}

fn route_case(case: &Value) -> Result<(), String> {
    use crate::agent::BlockCell;
    let mut document = crate::Document::new();
    // The case's catalogs: their local functions are declared (the renderer implements those
    // of the basic catalog by name), their agent functions declared without an implementation.
    for catalog in case.get("catalogs").and_then(Value::as_array).into_iter().flatten() {
        let mut functions = Map::new();
        for local in catalog.get("localFunctions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            functions.insert(local.to_string(), json!({}));
        }
        for (name, def) in catalog.get("agentFunctions").and_then(Value::as_object).into_iter().flatten() {
            let mut function = def.as_object().cloned().unwrap_or_default();
            if let Some(args) = function.remove("args") {
                function.insert("properties".into(), json!({ "args": args }));
            }
            functions.insert(name.clone(), Value::Object(function));
        }
        let json = json!({ "catalogId": catalog["catalogId"], "functions": functions });
        document.add_catalog(json)?;
    }
    let mut create = json!({ "surfaceId": "main" });
    if let Some(catalog) = case["surface"].get("catalogId") {
        create["catalogId"] = catalog.clone();
    }
    if let Some(data) = case.get("dataModel") {
        create["dataModel"] = data.clone();
    }
    let create = json!({ "version": "1.0", "createSurface": create });
    document.apply_json(&create.to_string()).map_err(|e| e.message)?;
    let routing = case["surface"].get("outboundListener") != Some(&Value::Bool(false));
    // (expression, is a check, errors it reported last time, evaluated before)
    let mut bindings: Vec<(Value, bool, Vec<String>, bool)> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut calls: Vec<String> = Vec::new();
    for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
        let mut sent: Vec<Value> = Vec::new();
        let mut reevaluate = false;
        let kind = step.get("as").and_then(Value::as_str).unwrap_or("binding");
        if let Some(expr) = step.get("evaluate") {
            match kind {
                "action" | "event" => {
                    let action = if kind == "action" { json!({ "functionCall": expr }) } else { json!({ "event": expr }) };
                    if let crate::ActionEffect::Send(out) = document.run_action("main", "c", "", None, &action) {
                        sent.extend(out.iter().map(|m| serde_json::from_str::<Value>(m).unwrap()));
                    }
                }
                _ => {
                    bindings.push((expr.clone(), kind == "check", Vec::new(), false));
                    reevaluate = true;
                }
            }
        } else if let Some(respond) = step.get("respond") {
            let n = respond["call"].as_u64().unwrap() as usize;
            let mut body = json!({ "functionCallId": calls.get(n).ok_or(format!("step {i}: no call {n}"))? });
            for key in ["value", "error"] {
                if let Some(v) = respond.get(key) {
                    body[key] = v.clone();
                }
            }
            let response = json!({ "version": "1.0", "agentFunctionResponse": body });
            let outcome = document.apply_json(&response.to_string()).map_err(|e| e.message)?;
            sent.extend(outcome.outbound.iter().map(|m| serde_json::from_str::<Value>(m).unwrap()));
            reevaluate = true;
        } else if let Some(update) = step.get("updateData") {
            let body = json!({ "surfaceId": "main", "path": update["path"], "value": update["value"] });
            document.apply_json(&json!({ "version": "1.0", "updateDataModel": body }).to_string()).map_err(|e| e.message)?;
            reevaluate = true;
        } else if step.get("deleteSurface").is_some() {
            let delete = json!({ "version": "1.0", "deleteSurface": { "surfaceId": "main" } });
            document.apply_json(&delete.to_string()).map_err(|e| e.message)?;
            bindings.clear();
            values.clear();
        } else if step.get("cancelSurfaceCalls").is_some() {
            document.cancel_agent_calls("main");
        }
        let mut errors: Vec<(String, String)> = Vec::new();
        if reevaluate && let Some(surface) = document.surface("main") {
            values.clear();
            for (expr, check, last, seen) in &mut bindings {
                let reported = RefCell::new(Vec::new());
                let block = BlockCell::default();
                let mut scope = surface.scope("", None).reporting(&reported).blocking(&block).fresh(!*seen);
                *seen = true;
                if !routing {
                    scope = scope.local();
                }
                let value = if *check {
                    Value::Bool(crate::eval::first_failed_check(&json!([{ "condition": expr }]), &scope).is_none())
                } else {
                    crate::eval::eval(expr, &scope)
                };
                values.push(value);
                let now: Vec<String> = reported.into_inner().iter().map(|e| format!("{}|{}", e.code, e.message)).collect();
                for error in now.iter().filter(|e| !last.contains(e)) {
                    let (code, message) = error.split_once('|').unwrap();
                    errors.push((code.to_string(), message.to_string()));
                }
                *last = now;
            }
        }
        sent.extend(document.take_agent_calls().iter().map(|m| serde_json::from_str::<Value>(m).unwrap()));
        let mut outbound = Vec::new();
        let mut actions = Vec::new();
        for message in &sent {
            if let Some(call) = message.get("callAgentFunction") {
                calls.push(call["functionCallId"].as_str().unwrap().to_string());
                outbound.push(call["callFunction"].clone());
            } else if let Some(error) = message.get("error") {
                let code = error["code"].as_str().unwrap_or_default().to_string();
                errors.push((code, error["message"].as_str().unwrap_or_default().to_string()));
            } else if let Some(action) = message.get("action") {
                actions.push(json!({ "name": action["name"], "context": action["context"] }));
            }
        }
        let mut expected: Vec<Value> = step.get("expectOutbound").and_then(Value::as_array).cloned().unwrap_or_default();
        if step.get("outboundInAnyOrder") == Some(&Value::Bool(true)) {
            outbound.sort_by_key(|v| v.to_string());
            expected.sort_by_key(|v| v.to_string());
        }
        if outbound != expected {
            return Err(format!("step {i}: sent {outbound:?}, expected {expected:?}"));
        }
        if let Some(expect) = step.get("expectValues")
            && Value::Array(values.clone()) != *expect
        {
            return Err(format!("step {i}: values {values:?}, expected {expect}"));
        }
        let expected_errors = step.get("expectErrors").and_then(Value::as_array).cloned().unwrap_or_default();
        let errors_match = expected_errors.len() == errors.len()
            && expected_errors.iter().all(|e| {
                errors.iter().any(|(code, message)| {
                    e["code"] == code.as_str() && e.get("message").and_then(Value::as_str).is_none_or(|m| message.contains(m))
                })
            });
        if !errors_match {
            return Err(format!("step {i}: errors {errors:?}, expected {expected_errors:?}"));
        }
        let expected_actions = step.get("expectActions").and_then(Value::as_array).cloned().unwrap_or_default();
        if actions != expected_actions {
            return Err(format!("step {i}: actions {actions:?}, expected {expected_actions:?}"));
        }
    }
    Ok(())
}

/// Composition constraints (`allowedParents`, `allowedChildren`) of custom catalogs.
#[test]
fn composition_constraints() {
    const NOT_YET: &[&str] = &[
        // Strict mode reports only the components a message sends as unreachable (an earlier
        // placeholder replaced by an incremental update is left behind, not an error).
        "test_composition_dropped_child_is_reported_as_orphan",
    ];
    let failures = validate("composition_constraints");
    let unexpected: Vec<&String> = failures.iter().filter(|f| !NOT_YET.iter().any(|n| f.starts_with(n))).collect();
    let fixed: Vec<&&str> = NOT_YET.iter().filter(|n| !failures.iter().any(|f| f.starts_with(**n))).collect();
    assert!(unexpected.is_empty() && fixed.is_empty(), "failing: {unexpected:#?}\nnow passing: {fixed:?}");
}

/// Loading catalog documents (`from_json` cases with an inline catalog): what is refused, and
/// the components and functions a loaded catalog offers.
#[test]
fn catalog_loading() {
    let mut failures = Vec::new();
    let mut count = 0;
    for case in suite("catalog") {
        let Some(json) = case.get("catalog").filter(|_| case["action"] == "from_json") else { continue };
        if case.get("protocolVersion").is_some_and(|v| v != "1.0") || json.get("protocolVersion").is_some_and(|v| v != "1.0") {
            continue;
        }
        count += 1;
        let name = case["name"].as_str().unwrap();
        let id = case.get("catalogId").and_then(Value::as_str);
        let result = crate::schema::Catalog::from_json(json.clone(), id);
        match (result, case.get("expectError")) {
            (Ok(_), Some(_)) => failures.push(format!("{name}: loaded")),
            (Err(e), Some(expect)) => {
                if let Some(message) = expect.get("message").and_then(Value::as_str).filter(|m| !e.contains(m)) {
                    failures.push(format!("{name}: refused with {e:?}, expected {message:?}"));
                }
            }
            (Err(e), None) => failures.push(format!("{name}: refused: {e}")),
            (Ok(catalog), None) => {
                let expect = &case["expect"];
                if let Some(expected) = expect.get("catalogId").filter(|e| **e != catalog.id.as_str()) {
                    failures.push(format!("{name}: id {}, expected {expected}", catalog.id));
                }
                // Listed names (an array), or the entries of an expected catalog (an object).
                let names = |key: &str| -> Vec<String> {
                    match expect.get(key) {
                        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                        Some(Value::Object(map)) => map.keys().cloned().collect(),
                        _ => Vec::new(),
                    }
                };
                for component in names("components").iter().filter(|c| !catalog.has_component(c)) {
                    failures.push(format!("{name}: no component {component}"));
                }
                for function in names("functions").iter().filter(|f| catalog.function(f).is_none()) {
                    failures.push(format!("{name}: no function {function}"));
                }
                // Entries a union leaves out are not offered.
                if name.contains("filters_entries") && (catalog.has_component("Unlisted") || catalog.function("unlisted").is_some()) {
                    failures.push(format!("{name}: unlisted entries offered"));
                }
            }
        }
    }
    assert!(count > 15);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
