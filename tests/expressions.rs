//! Tests for expressions.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::{Value, json};
use std::path::PathBuf;

fn render(source: &str, data: &Value) -> Result<String, Error> {
    Sword::default().render_source("expressions", source, data)
}

fn with_components() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    )
}

#[test]
fn truthiness_is_defined_for_json_values() {
    for (value, expected) in [
        (json!(false), "F"),
        (json!(null), "F"),
        (json!(0), "F"),
        (json!("0"), "T"),
        (json!(""), "F"),
        (json!([]), "F"),
        (json!({}), "F"),
        (json!(true), "T"),
        (json!(-1), "T"),
        (json!("false"), "T"),
        (json!([0]), "T"),
        (json!({"x":null}), "T"),
    ] {
        assert_eq!(
            render("@if(value)T@else F@endif", &json!({"value":value}))
                .unwrap()
                .trim(),
            expected,
            "{value}"
        );
    }
}

#[test]
fn interpolation_and_nested_lookup_distinguish_null_from_missing() {
    let data = json!({"order":{"customer":{"name":"<Ada>"},"nullable":null,"items":["first"]}});
    assert_eq!(
        render(
            "{{ order.customer.name }}|{{ order.nullable }}|{{ order.items[0] }}",
            &data
        )
        .unwrap(),
        "&lt;Ada&gt;|None|first"
    );
    assert_eq!(
        render("@if(order.nullable)T@else F@endif", &data)
            .unwrap()
            .trim(),
        "F"
    );
    assert_eq!(
        render("@if(order.nullable == none)T@endif", &data).unwrap(),
        "T"
    );
    for source in [
        "{{ absent }}",
        "@if(absent)T@endif",
        "{{ order.missing }}",
        "@if(order.missing == none)T@endif",
        "{{ order.nullable.name }}",
        "{{ absent.name }}",
    ] {
        assert!(
            matches!(render(source, &data), Err(Error::Render { .. })),
            "{source}"
        );
    }
}

#[test]
fn equality_and_ordered_comparisons_follow_the_contract() {
    let data = json!({"n":1,"s":"1","off":false,"zero":0,"nil":null,"array":[1,2],"other":[1,2],"object":{"key":1},"same_object":{"key":1},"empty_list":[],"empty_map":{}});
    for (expr, expected) in [
        ("n == 1.0", true),
        ("n == s", false),
        ("n != s", true),
        ("zero == off", true),
        ("true == 1", true),
        ("true == 2", false),
        ("nil == none", true),
        ("nil == off", false),
        ("nil == zero", false),
        ("nil == empty_list", false),
        ("array == other", true),
        ("object == same_object", true),
        ("empty_list == empty_map", false),
        ("1 < 2", true),
        ("2 <= 2", true),
        ("3 > 2", true),
        ("2 >= 3", false),
        ("'10' < '2'", true),
    ] {
        let source = format!("@if({expr})T@else F@endif");
        assert_eq!(
            render(&source, &data).unwrap().trim(),
            if expected { "T" } else { "F" },
            "{expr}"
        );
    }
}

#[test]
fn boolean_operators_short_circuit_and_return_operands() {
    let data = json!({"zero_text":"0", "empty":""});
    for (source, expected) in [
        ("{{ false and absent.field }}", "False"),
        ("{{ true or absent.field }}", "True"),
        ("{{ zero_text and 'kept' }}", "kept"),
        ("{{ zero_text or 'other' }}", "0"),
        ("{{ empty or 'fallback' }}", "fallback"),
        ("{{ not empty }}", "True"),
    ] {
        assert_eq!(render(source, &data).unwrap(), expected, "{source}");
    }
    for source in [
        "{{ true and absent.field }}",
        "{{ false or absent.field }}",
        "@if(true and absent)T@endif",
    ] {
        assert!(
            matches!(render(source, &data), Err(Error::Render { .. })),
            "{source}"
        );
    }
}

#[test]
fn bound_props_evaluate_the_same_expressions_and_reject_missing_values() {
    let sword = with_components();
    let cases = [
        ("<x-ignore :value=\"false and absent.field\" />", true),
        ("<x-ignore :value=\"true or absent.field\" />", true),
        ("<x-ignore :value=\"present\" />", true),
        ("<x-ignore :value=\"missing\" />", false),
        ("<x-ignore :value=\"true and missing\" />", false),
    ];
    for (source, succeeds) in cases {
        let result = sword.render_source("page", source, &json!({"present":null}));
        assert_eq!(result.is_ok(), succeeds, "{source}: {result:?}");
        if !succeeds {
            assert!(matches!(result, Err(Error::Render { .. })));
        }
    }
}

#[test]
fn missing_value_errors_keep_the_original_template_and_line() {
    let error = render(
        "start\n{{ order.customer.name }}",
        &json!({"order":{"customer":{}}}),
    )
    .unwrap_err();
    assert!(
        matches!(error, Error::Render { ref template, line: 2, .. } if template == "expressions"),
        "{error}"
    );
}

#[test]
fn defined_test_distinguishes_missing_from_explicit_null() {
    let data = json!({"obj":{"nil":null}});
    assert_eq!(
        render(
            "{{ absent is defined }}|{{ obj.missing is defined }}|{{ obj.nil is defined }}",
            &data
        )
        .unwrap(),
        "False|False|True"
    );
    assert!(matches!(
        render("{{ absent.child is defined }}", &data),
        Err(Error::Render { .. })
    ));
}

#[test]
fn bound_props_keep_null_values_and_string_truthiness() {
    let sword = with_components();
    let template = "<x-expression-value :value=\"value\" />";
    assert_eq!(
        sword
            .render_source("page", template, &json!({"value":null}))
            .unwrap()
            .trim(),
        "None| F"
    );
    assert_eq!(
        sword
            .render_source("page", template, &json!({"value":"0"}))
            .unwrap()
            .trim(),
        "0|T"
    );
}

#[test]
fn missing_bound_prop_keeps_the_caller_template_and_line() {
    let error = with_components()
        .render_source(
            "caller",
            "before\n<x-ignore :value=\"missing\" />",
            &json!({}),
        )
        .unwrap_err();
    assert!(
        matches!(error, Error::Render { ref template, line: 2, .. } if template == "caller"),
        "{error}"
    );
}
