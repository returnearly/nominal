use app::conditions::{CheckContext, ConditionError, ConditionEvaluator, Duration};
use serde_json::{Value, json};

fn evaluate(expression: &str, context: &CheckContext) -> bool {
    ConditionEvaluator::evaluate(expression, context)
        .unwrap_or_else(|error| panic!("{expression}: {error}"))
        .passed
}

fn http_context() -> CheckContext {
    http_context_with(|_| {})
}

fn http_context_with(configure: impl FnOnce(&mut CheckContext)) -> CheckContext {
    let mut context = CheckContext {
        status: Some(200),
        response_time_ms: Some(120),
        ip: Some("93.184.216.34".to_string()),
        connected: true,
        certificate_expiration_seconds: Some(86400 * 60),
        domain_expiration_seconds: Some(86400 * 400),
        body: json!({ "status": "UP" }),
        ..CheckContext::default()
    };

    configure(&mut context);

    if context.raw_body.is_none() {
        context.raw_body = Some(match &context.body {
            Value::String(body) => body.clone(),
            body => body.to_string(),
        });
    }

    context
}

fn with_body(body: Value) -> CheckContext {
    http_context_with(|context| context.body = body)
}

#[test]
fn evaluates_gatus_style_status_conditions() {
    assert!(evaluate("[STATUS] == 200", &http_context()));
    assert!(evaluate("[STATUS] < 300", &http_context_with(|c| c.status = Some(201))));
    assert!(evaluate(
        "[STATUS] <= 299",
        &http_context_with(|c| c.status = Some(299))
    ));
    assert!(evaluate("[STATUS] > 400", &http_context_with(|c| c.status = Some(403))));
    assert!(evaluate(
        "[STATUS] == any(200, 429)",
        &http_context_with(|c| c.status = Some(429))
    ));
    assert!(!evaluate(
        "[STATUS] == 200",
        &http_context_with(|c| c.status = Some(500))
    ));
}

#[test]
fn evaluates_connected_response_time_and_ip() {
    assert!(evaluate("[CONNECTED] == true", &http_context()));
    assert!(evaluate("[RESPONSE_TIME] < 500", &http_context()));
    assert!(!evaluate(
        "[RESPONSE_TIME] < 500",
        &http_context_with(|c| c.response_time_ms = Some(501))
    ));
    assert!(evaluate("[IP] == 93.184.216.34", &http_context()));
    assert!(evaluate("[IP] == pat(93.184.*)", &http_context()));
}

#[test]
fn evaluates_json_body_paths_len_has_and_pat() {
    let context = with_body(json!({
        "user": { "name": "john.doe" },
        "data": [{ "id": 1 }],
        "age": 1,
        "id": 1,
    }));

    assert!(evaluate("[BODY].user.name == john.doe", &context));
    assert!(evaluate("[BODY].data[0].id == 1", &context));
    assert!(evaluate("[BODY].age == [BODY].id", &context));
    assert!(evaluate("len([BODY].data) < 5", &context));
    assert!(evaluate("len([BODY].user.name) == 8", &context));
    assert!(evaluate("has([BODY].errors) == false", &context));
    assert!(evaluate("has([BODY].user) == true", &context));
    assert!(evaluate("[BODY].user.name == pat(john*)", &context));
    assert!(evaluate("[BODY].data[0].id == any(1, 2)", &context));
}

#[test]
fn matches_a_substring_in_the_raw_http_body() {
    let html = with_body(json!("<h1>Welcome home</h1>"));
    let json = with_body(json!({ "status": "UP", "message": "healthy" }));

    assert!(evaluate("[BODY] == pat(*Welcome*)", &html));
    assert!(!evaluate("[BODY] == pat(*goodbye*)", &html));
    assert!(evaluate(r#"[BODY] == pat(*"status":"UP"*)"#, &json));
    assert!(!evaluate("[BODY] == pat(*missing*)", &json));
}

#[test]
fn evaluates_redirect_urls_and_wildcard_prefixes() {
    let context = http_context_with(|c| c.redirect_url = Some("https://example.com/app/home".to_string()));

    assert!(evaluate("[REDIRECT] == https://example.com/app/home", &context));
    assert!(evaluate("[REDIRECT] == pat(https://example.com/app/*)", &context));
    assert!(!evaluate("[REDIRECT] == pat(https://other.example.com/*)", &context));
    assert!(!evaluate("[REDIRECT] == https://example.com/login", &context));
    assert!(!evaluate("[REDIRECT] == https://example.com/app/home", &http_context()));
}

#[test]
fn evaluates_certificate_expiration_durations() {
    assert!(evaluate(
        "[CERTIFICATE_EXPIRATION] > 48h",
        &http_context_with(|c| c.certificate_expiration_seconds = Some(49 * 3600)),
    ));
    assert!(!evaluate(
        "[CERTIFICATE_EXPIRATION] > 48h",
        &http_context_with(|c| c.certificate_expiration_seconds = Some(3600)),
    ));
}

#[test]
fn evaluates_domain_expiration_durations() {
    assert!(evaluate(
        "[DOMAIN_EXPIRATION] > 720h",
        &http_context_with(|c| c.domain_expiration_seconds = Some(721 * 3600)),
    ));
    assert!(!evaluate(
        "[DOMAIN_EXPIRATION] > 720h",
        &http_context_with(|c| c.domain_expiration_seconds = Some(24 * 3600)),
    ));
}

#[test]
fn evaluates_dns_response_codes_and_answer_bodies() {
    let context = CheckContext {
        connected: true,
        body: json!("93.184.216.34"),
        raw_body: Some("93.184.216.34".to_string()),
        dns_rcode: Some("NOERROR".to_string()),
        ..CheckContext::default()
    };

    assert!(evaluate("[DNS_RCODE] == NOERROR", &context));
    assert!(!evaluate("[DNS_RCODE] == NXDOMAIN", &context));
    assert!(evaluate("[BODY] == 93.184.216.34", &context));
}

#[test]
fn treats_inverted_http_success_as_a_normal_condition() {
    assert!(evaluate(
        "[STATUS] == 403",
        &http_context_with(|c| c.status = Some(403))
    ));
    assert!(!evaluate("[STATUS] == 403", &http_context()));
}

#[test]
fn fails_missing_json_paths_instead_of_throwing() {
    let outcome = ConditionEvaluator::evaluate("[BODY].missing == yes", &http_context()).unwrap();

    assert!(!outcome.passed);
    assert_eq!(outcome.to_result().actual, Value::Null);
}

#[test]
fn requires_a_comparator() {
    assert!(matches!(
        ConditionEvaluator::evaluate("[STATUS]", &http_context()),
        Err(ConditionError::Invalid(_))
    ));
}

#[test]
fn requires_at_least_one_condition_to_pass_all_passed() {
    assert!(!ConditionEvaluator::all_passed(&[]));

    let outcomes = ConditionEvaluator::evaluate_all(&["[STATUS] == 200".to_string()], &http_context()).unwrap();

    assert!(ConditionEvaluator::all_passed(&outcomes));
}

#[test]
fn rejects_ordering_comparators_for_patterns_and_any() {
    let pattern = ConditionEvaluator::evaluate("[BODY] < pat(*UP*)", &http_context());
    let any = ConditionEvaluator::evaluate("[STATUS] > any(200, 201)", &http_context());

    assert!(matches!(pattern, Err(ConditionError::Invalid(message)) if message == "pat() only supports == and !=."));
    assert!(matches!(any, Err(ConditionError::Invalid(message)) if message == "any() only supports == and !=."));
}

#[test]
fn negates_patterns_and_any_with_not_equals() {
    assert!(evaluate("[STATUS] != any(500, 503)", &http_context()));
    assert!(!evaluate("[IP] != pat(93.*)", &http_context()));
}

#[test]
fn converts_duration_literals_to_whole_seconds() {
    assert_eq!(Duration::parse("50ms"), Some(1));
    assert_eq!(Duration::parse("1500ms"), Some(2));
    assert_eq!(Duration::parse("48h"), Some(48 * 3600));
    assert_eq!(Duration::parse("2d"), Some(2 * 86400));
    assert_eq!(Duration::parse("2w"), None);
    assert!(evaluate("[CERTIFICATE_EXPIRATION] > 50ms", &http_context()));
}

#[test]
fn records_actual_values_in_the_stored_shape() {
    let connected = ConditionEvaluator::evaluate("[CONNECTED] == true", &http_context()).unwrap();
    let status = ConditionEvaluator::evaluate("[STATUS] == 200", &http_context()).unwrap();

    assert_eq!(connected.to_result().actual, json!("true"));
    assert_eq!(status.to_result().actual, json!(200));
    assert!(status.to_result().passed);
}

#[test]
fn matches_patterns_in_bodies_longer_than_4096_bytes() {
    let body = format!("{}Welcome CAFÉ{}", "x".repeat(5000), "y".repeat(800));
    let context = with_body(Value::String(body));

    for pattern in ["*Welcome*", "*welcome*", "*W?lcome*", "*café*", "xxx*", "*yyy"] {
        assert!(evaluate(&format!("[BODY] == pat({pattern})"), &context), "{pattern}");
    }

    assert!(!evaluate("[BODY] == pat(*goodbye*)", &context));
    assert!(evaluate("[BODY] != pat(*goodbye*)", &context));
}

#[test]
fn validation_accepts_every_expression_that_can_run() {
    for expression in [
        "[STATUS] == 200",
        "[STATUS] == any(200, 204)",
        "[BODY] == pat(*ok*)",
        "has([BODY].errors) == false",
        "len([BODY].items) > 0",
        "[BODY][0].id == 1",
        "[CERTIFICATE_EXPIRATION] > 48h",
        "[RESPONSE_TIME] < [STATUS]",
    ] {
        assert!(ConditionEvaluator::validate(expression).is_ok(), "{expression}");
    }

    for expression in [
        "",
        "nonsense",
        "[STATUS] ==",
        "[NOPE] == 1",
        "[BODY]status == ok",
        "has([BODY]status) == true",
        "[BODY].a > pat(x)",
        "[STATUS] < any(1, 2)",
    ] {
        assert!(ConditionEvaluator::validate(expression).is_err(), "{expression}");
    }
}
