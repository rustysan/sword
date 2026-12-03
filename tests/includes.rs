//! Tests for includes.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;
use std::path::PathBuf;

fn engine() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/includes"),
            ])
            .build()
            .unwrap(),
    )
}

fn render(source: &str, data: serde_json::Value) -> Result<String, Error> {
    engine().render_source("page", source, &data)
}

#[test]
fn data_values_use_the_including_scope_and_shadow_it_only_inside() {
    let source = "@include('leaf', {'a': 'y', 'b': a})|{{ a }}";
    assert_eq!(render(source, json!({"a": "x"})).unwrap(), "[y|x]|x");
}

#[test]
fn the_included_view_sees_the_parent_scope() {
    assert_eq!(
        render("@include('scoped')", json!({"a": 7})).unwrap(),
        "(a=7)"
    );
}

#[test]
fn skipped_branches_never_open_their_views() {
    for source in [
        "@includeWhen(false, 'absent')",
        "@includeUnless(true, 'absent')",
        "@includeIf('absent')",
        "@includeFirst(['leaf', 'absent'], {'a': 1, 'b': 2})",
    ] {
        render(source, json!({})).unwrap_or_else(|error| panic!("{source}: {error}"));
    }
}

#[test]
fn condition_and_data_are_not_evaluated_when_the_branch_is_skipped() {
    // `boom` is undefined, which is an error if it is ever evaluated.
    assert_eq!(
        render(
            "@includeWhen(false, 'leaf', {'a': boom, 'b': 1})",
            json!({})
        )
        .unwrap(),
        ""
    );
}

#[test]
fn include_first_reports_when_no_view_exists() {
    let error = render("@includeFirst(['one', 'two'])", json!({})).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("none of the views exist: one, two"),
        "{error}"
    );
}

#[test]
fn include_first_picks_the_first_view_that_exists() {
    assert_eq!(
        render(
            "@includeFirst(['absent', 'leaf', 'scoped'], {'a': 1, 'b': 2})",
            json!({})
        )
        .unwrap(),
        "[1|2]"
    );
}

#[test]
fn a_conditional_self_include_hits_the_cycle_check() {
    let error = render("@include('loop-self')", json!({"go": true})).unwrap_err();
    assert!(matches!(error, Error::Cycle(_)), "{error:?}");
    assert_eq!(
        render("@include('loop-self')", json!({"go": false})).unwrap(),
        "<x>"
    );
}

#[test]
fn each_binds_item_and_key_and_shares_the_outer_scope() {
    assert_eq!(
        render(
            "@each('row', items, 'item')",
            json!({"items": ["a", "b"], "outer": "o"})
        )
        .unwrap(),
        "0:a:o;1:b:o;"
    );
    assert_eq!(
        render(
            "@each('row', items, 'item')",
            json!({"items": {"k": "v"}, "outer": "o"})
        )
        .unwrap(),
        "k:v:o;"
    );
}

#[test]
fn each_uses_the_empty_view_or_raw_text_and_escapes_nothing_in_raw() {
    let data = json!({"items": [], "outer": "o", "a": "A", "b": "B"});
    assert_eq!(
        render("@each('row', items, 'item', 'leaf')", data.clone()).unwrap(),
        "[A|B]"
    );
    assert_eq!(
        render("@each('row', items, 'item', 'raw|<none>')", data.clone()).unwrap(),
        "<none>"
    );
    assert_eq!(render("@each('row', items, 'item')", data).unwrap(), "");
}

#[test]
fn each_rejects_values_that_are_not_collections() {
    let error = render("@each('row', items, 'item')", json!({"items": "text"})).unwrap_err();
    assert!(error.to_string().contains("sequence or a map"), "{error}");
}

#[test]
fn each_keeps_loop_metadata_of_the_enclosing_loop() {
    assert_eq!(
        render(
            "@foreach(groups as group)@each('row', group, 'item')@if(loop.last)!@endif@endforeach",
            json!({"groups": [["a"], ["b"]], "outer": "o"})
        )
        .unwrap(),
        "0:a:o;0:b:o;!"
    );
}

#[test]
fn errors_inside_an_included_view_point_at_the_view_and_the_caller() {
    let error = render("line one\n  @include('broken', {'a': 1})", json!({})).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("broken:2"), "{text}");
    assert!(text.contains("page:2:3"), "{text}");
}

#[test]
fn malformed_includes_are_rejected_with_a_location() {
    for (source, expected) in [
        ("@include('leaf', [1])", "include data must be an object"),
        ("@include('leaf', {a: 1})", "keys must be quoted"),
        ("@include('leaf', {'a' 1})", "needs `'key': value`"),
        (
            "@include('leaf', {'__sword_x': 1})",
            "invalid include data key",
        ),
        ("@include('leaf', {'loop': 1})", "invalid include data key"),
        (
            "@include('leaf', {'a': 1, 'a': 2})",
            "duplicate include data key",
        ),
        ("@include('leaf', {'a': })", "expression"),
        ("@include(view)", "quoted view name"),
        ("@include('leaf', {'a': 1}, 3)", "expected @include"),
        ("@includeWhen('leaf')", "expected a condition"),
        ("@includeFirst('leaf')", "list of view names"),
        ("@includeFirst([])", "view name"),
        ("@each('row', items)", "expected @each"),
        ("@each('row', items, item)", "quoted item name"),
        ("@each('row', items, 'key')", "quoted item name"),
        ("@each('row', items, 'item', empty)", "quoted empty view"),
    ] {
        let error = render(source, json!({})).unwrap_err().to_string();
        assert!(error.contains(expected), "{source}: {error}");
        assert!(error.contains("page:1:1"), "{source}: {error}");
    }
}

#[test]
fn the_new_names_are_plain_text_without_an_argument_list() {
    assert_eq!(
        render("me@each.dev @includeIf @includeFirst", json!({})).unwrap(),
        "me@each.dev @includeIf @includeFirst"
    );
}

#[test]
fn else_works_after_isset_empty_and_unless_as_in_blade() {
    let source = "@isset(a)y@else n@endisset|@empty(b)e@else f@endempty|@unless(c)u@else v@endunless|@isset(a)@elseif(c)z@endisset";
    assert_eq!(
        render(source, json!({"a": 1, "b": [1], "c": false})).unwrap(),
        "y| f|u|"
    );
    assert_eq!(
        render(source, json!({"a": null, "b": [], "c": true})).unwrap(),
        " n|e| v|z"
    );
}
