//! Tests for aware loops.
use rust_avel_sword::{Config, Sword};
use serde_json::json;
use std::path::PathBuf;

fn aware_engine() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/aware"),
            ])
            .build()
            .unwrap(),
    )
}

fn render(source: &str, data: serde_json::Value) -> Result<String, rust_avel_sword::Error> {
    Sword::default().render_source("page", source, &data)
}

#[test]
fn aware_defaults_are_only_evaluated_when_no_ancestor_supplies_the_value() {
    let engine = aware_engine();
    // `boom` is undefined, so evaluating the default would be an error.
    assert_eq!(
        engine
            .render_source(
                "page",
                "<x-holder c=\"up\"><x-probe /></x-holder>",
                &json!({})
            )
            .unwrap(),
        "<i>[up]</i>"
    );
    assert!(
        engine
            .render_source("page", "<x-probe />", &json!({}))
            .is_err()
    );
}

#[test]
fn aware_without_a_default_is_none_and_the_nearest_ancestor_wins() {
    let engine = aware_engine();
    let output = engine
        .render_source(
            "page",
            "<x-holder a=\"1\" b=\"far\"><x-holder b=\"near\"><x-pair /></x-holder></x-holder>|<x-pair />",
            &json!({}),
        )
        .unwrap();
    assert_eq!(output, "<i><i>[1|near]</i></i>|[None|dflt]");
}

#[test]
fn aware_values_reach_views_included_from_the_component() {
    let output = aware_engine()
        .render_source(
            "page",
            "<x-holder c=\"up\"><x-host /></x-holder>",
            &json!({}),
        )
        .unwrap();
    assert_eq!(output, "<i><up></i>");
}

#[test]
fn aware_values_do_not_leak_to_siblings_after_the_parent_closes() {
    let output = aware_engine()
        .render_source(
            "page",
            "<x-holder a=\"1\"><x-pair /></x-holder><x-pair />",
            &json!({}),
        )
        .unwrap();
    assert_eq!(output, "<i>[1|dflt]</i>[None|dflt]");
}

#[test]
fn bound_props_are_visible_to_descendants() {
    let output = aware_engine()
        .render_source(
            "page",
            "<x-holder :a=\"value\"><x-pair /></x-holder>",
            &json!({"value": "<v>"}),
        )
        .unwrap();
    assert_eq!(output, "<i>[&lt;v&gt;|dflt]</i>");
}

#[test]
fn malformed_aware_directives_are_rejected() {
    let engine = aware_engine();
    for (name, source, expected) in [
        ("page", "@aware(['a'])", "only valid in components"),
        ("components.x", "@aware('a')", "expects a list"),
        ("components.x", "@aware([a])", "prop name must be quoted"),
        (
            "components.x",
            "@aware(['a', 'a'])",
            "duplicate @aware prop",
        ),
        (
            "components.x",
            "@aware(['slot'])",
            "invalid or duplicate @aware prop",
        ),
        ("components.x", "@aware(['a' => ])", "expression"),
    ] {
        let error = engine
            .render_source(name, source, &json!({}))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{source}: {error}");
    }
    assert_eq!(
        render("me@aware.dev @aware", json!({})).unwrap(),
        "me@aware.dev @aware"
    );
}

#[test]
fn loop_metadata_covers_blade_fields() {
    let source = "@foreach(items as item){{ loop.index }}{{ loop.iteration }}/{{ loop.remaining }}/{{ loop.count }}/{{ loop.first }}{{ loop.last }}/{{ loop.even }}{{ loop.odd }}/{{ loop.depth }};@endforeach";
    assert_eq!(
        render(source, json!({"items": ["a", "b", "c"]})).unwrap(),
        "01/2/3/TrueFalse/FalseTrue/1;12/1/3/FalseFalse/TrueFalse/1;23/0/3/FalseTrue/FalseTrue/1;"
    );
}

#[test]
fn parent_loops_are_reachable_and_restored() {
    let source = "@foreach(rows as row)@foreach(row as cell){{ loop.parent.index }}{{ loop.parent.count }}{{ loop.depth }}{{ loop.parent.depth }} @endforeach|{{ loop.index }}{{ loop.depth }}@endforeach";
    assert_eq!(
        render(source, json!({"rows": [[1, 2], [3]]})).unwrap(),
        "0221 0221 |011221 |11"
    );
}

#[test]
fn a_top_level_loop_has_no_parent() {
    assert_eq!(
        render(
            "@foreach(items as item)@if(loop.parent)p@else-@endif@endforeach",
            json!({"items": [1, 2]})
        )
        .unwrap(),
        "--"
    );
    assert!(
        render(
            "@foreach(items as item){{ loop.parent.index }}@endforeach",
            json!({"items": [1]})
        )
        .is_err()
    );
}

#[test]
fn loops_over_maps_have_counts_and_the_new_fields_read_caller_data_outside_loops() {
    let source = "@foreach(map as value){{ loop.count }}{{ loop.remaining }}@endforeach|{{ loop.count }}{{ loop.depth }}{{ loop.parent }}";
    let data = json!({"map": {"a": 1, "b": 2}, "loop": {"count": 9, "depth": 8, "parent": "p"}});
    assert_eq!(render(source, data).unwrap(), "2120|98p");
}

#[test]
fn quoted_loop_text_is_not_rewritten_for_the_new_fields() {
    assert_eq!(
        render(
            "@foreach(items as item){{ 'loop.count loop.depth' }}@endforeach",
            json!({"items": [1]})
        )
        .unwrap(),
        "loop.count loop.depth"
    );
}
