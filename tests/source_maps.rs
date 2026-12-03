//! Tests for source maps.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;
use std::path::PathBuf;

fn engine() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/diagnostics"),
            ])
            .build()
            .unwrap(),
    )
}

fn failure(source: &str) -> (String, usize, String) {
    match engine()
        .render_source("root", source, &json!({}))
        .unwrap_err()
    {
        Error::Render {
            template,
            line,
            message,
        } => (template, line, message),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn root_compile_and_render_errors_point_to_original_source() {
    for (source, expected) in [
        ("Hello\n{{ missing.name }}", "undefined"),
        ("Hello\n{{ 1 + }}", "syntax error"),
    ] {
        let (template, line, message) = failure(source);
        assert_eq!((template.as_str(), line), ("root", 2));
        assert!(message.contains(expected), "{message}");
        assert!(message.contains("column"), "{message}");
    }
}

#[test]
fn includes_report_original_file_and_callers_for_compile_and_render_errors() {
    for (name, expected) in [
        ("inner.child", "undefined"),
        ("inner.compile", "syntax error"),
    ] {
        let (template, line, message) = failure(&format!("Hello\n@include('{name}')"));
        assert_eq!((template.as_str(), line), (name, 2));
        assert!(message.contains(expected), "{message}");
        assert!(
            message.contains(&format!("{}.sword.html:2", name.replace('.', "/"))),
            "{message}"
        );
        assert!(message.contains("called from root:2:1"), "{message}");
    }
    let (template, line, message) = failure("Hello\n@include('inner.parent')");
    assert_eq!((template.as_str(), line), ("inner.child", 2));
    assert!(message.contains("inner/parent.sword.html:3:1"), "{message}");
    assert!(message.contains("called from root:2:1"), "{message}");
}

#[test]
fn layout_and_component_errors_point_to_the_nested_template() {
    for (source, expected, caller) in [
        (
            "@extends('layouts.broken')\n@section('content')ok@endsection",
            "layouts.broken",
            "root:1:1",
        ),
        ("Hello\n<x-broken />", "components.broken", "root:2:1"),
    ] {
        let (template, line, message) = failure(source);
        assert_eq!((template.as_str(), line), (expected, 2));
        assert!(
            message.contains(&format!("{}.sword.html:2", expected.replace('.', "/"))),
            "{message}"
        );
        assert!(
            message.contains(&format!("called from {caller}")),
            "{message}"
        );
    }
}

#[test]
fn caller_slot_errors_identify_the_slot_and_component_tag() {
    let (template, line, message) = failure("Hello\n<x-frame>\n{{ missing.name }}\n</x-frame>");
    assert_eq!((template.as_str(), line), ("root", 3));
    assert!(message.contains("column 4"), "{message}");
    assert!(message.contains("component slot in root:2:1"), "{message}");
}

#[test]
fn multiline_directives_and_component_props_map_to_the_expression() {
    for (source, line, column) in [
        ("Hello\n<x-frame\n :value=\"missing.name\"\n />", 3, 10),
        ("Hello\n@if(\n missing.name\n)yes@endif", 3, 2),
        (
            "Hello\n@foreach(\n missing as item\n){{ item }}@endforeach",
            3,
            2,
        ),
    ] {
        let (template, actual, message) = failure(source);
        assert_eq!(
            (template.as_str(), actual),
            ("root", line),
            "{source}: {message}"
        );
        assert!(message.contains(&format!("column {column}")), "{message}");
    }
}

#[test]
fn multiline_component_default_points_to_the_original_expression() {
    let (template, line, message) = failure("<x-default-broken />");
    assert_eq!(
        (template.as_str(), line),
        ("components.default-broken", 2),
        "{message}"
    );
    assert!(message.contains("column 16"), "{message}");
    assert!(
        message.contains("components/default-broken.sword.html:2:16"),
        "{message}"
    );
}

#[test]
fn nested_slot_reports_the_nearest_component_call_site() {
    let source = "<x-frame>\n<x-frame>\n{{ missing.name }}\n</x-frame>\n</x-frame>";
    let (template, line, message) = failure(source);
    assert_eq!((template.as_str(), line), ("root", 3));
    assert!(message.contains("component slot in root:2:1"), "{message}");
}

#[test]
fn root_file_render_errors_include_the_original_path() {
    let error = engine().render("inner.child", &json!({})).unwrap_err();
    let text = error.to_string();
    assert!(
        matches!(error, Error::Render { ref template, line: 2, .. } if template == "inner.child")
    );
    assert!(text.contains("inner/child.sword.html:2:7"), "{text}");
}

#[test]
fn named_slot_error_points_to_caller_and_component() {
    let source = "<x-frame>\n<x-slot name=\"header\">\n{{ missing.name }}\n</x-slot>\n</x-frame>";
    let (template, line, message) = failure(source);
    assert_eq!((template.as_str(), line), ("root", 3));
    assert!(message.contains("column 4"), "{message}");
    assert!(message.contains("component slot in root:1:1"), "{message}");
}

#[test]
fn bound_expression_location_is_not_confused_by_an_attribute_literal() {
    let source = "<x-frame\n :value=\"missing.name\"\n title=\":other='missing.name'\"\n />";
    let (template, line, message) = failure(source);
    assert_eq!((template.as_str(), line), ("root", 2), "{message}");
    assert!(message.contains("column 10"), "{message}");
}

#[test]
fn repeated_bound_expressions_map_to_the_prop_evaluated_first() {
    let source = "<x-frame\n :first=\"missing.name\"\n :second=\"missing.name\"\n />";
    let (template, line, message) = failure(source);
    assert_eq!((template.as_str(), line), ("root", 2), "{message}");
    assert!(message.contains("column 10"), "{message}");
}

#[test]
fn repeated_defaults_map_to_the_first_failing_default() {
    let (template, line, message) = failure("<x-duplicate-default />");
    assert_eq!(
        (template.as_str(), line),
        ("components.duplicate-default", 2),
        "{message}"
    );
    assert!(message.contains("column 16"), "{message}");
}

#[test]
fn multiline_attribute_default_points_to_its_expression() {
    let (template, line, message) = failure("<x-attribute-broken />");
    assert_eq!(
        (template.as_str(), line),
        ("components.attribute-broken", 2),
        "{message}"
    );
    assert!(message.contains("column 16"), "{message}");
}

#[test]
fn columns_count_unicode_characters_in_the_original_source() {
    let (template, line, message) = failure("猫🙂 {{ missing.name }}");
    assert_eq!((template.as_str(), line), ("root", 1));
    assert!(message.contains("column 7"), "{message}");
}

#[test]
fn multiline_directive_compile_error_points_to_its_closing_line() {
    let (template, line, message) = failure("Hello\n@if(\n value +\n)yes@endif");
    assert_eq!((template.as_str(), line), ("root", 4), "{message}");
    assert!(message.contains("syntax error"), "{message}");
    assert!(!message.contains("column"), "{message}");
}

#[test]
fn parser_errors_in_includes_keep_the_nested_path_and_call_site() {
    let error = engine()
        .render_source(
            "root",
            "Before\n@include('inner.parser-broken')",
            &json!({}),
        )
        .unwrap_err();
    match error {
        Error::Syntax {
            template,
            line,
            column,
            message,
        } => {
            assert_eq!(
                (template.as_str(), line, column),
                ("inner.parser-broken", 2, 1)
            );
            assert!(
                message.contains("inner/parser-broken.sword.html:2:1"),
                "{message}"
            );
            assert!(message.contains("called from root:2:1"), "{message}");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn mapped_errors_do_not_include_unrelated_render_data() {
    let error = engine()
        .render_source(
            "root",
            "{{ missing.name }}",
            &json!({"secret":"private-render-value"}),
        )
        .unwrap_err();
    assert!(!format!("{error:?}").contains("private-render-value"));
    assert!(!error.to_string().contains("private-render-value"));
}
