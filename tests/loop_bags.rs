//! Tests for loop bags.
use rust_avel_sword::Sword;
use serde_json::json;

#[test]
fn named_bags_and_default_are_isolated_and_escaped() {
    let source = "@error('email')D:{{ message }}@enderror|@error('email', 'login')L:{{ message }}@enderror|@error('email','missing')bad@enderror";
    let data =
        json!({"errors":{"email":["<register>"]},"form_errors":{"login":{"email":["<login>"]}}});
    assert_eq!(
        Sword::default()
            .render_source("forms", source, &data)
            .unwrap(),
        "D:&lt;register&gt;|L:&lt;login&gt;|"
    );
    assert_eq!(
        Sword::default()
            .render_source("forms", source, &json!({}))
            .unwrap(),
        "||"
    );
}

#[test]
fn loop_metadata_restores_outer_loop_including_empty_branch() {
    let source = "@foreach(groups as group){{ loop.index }}:{{ loop.iteration }}:{{ loop.first }}:{{ loop.last }}[@forelse(group as item){{ loop.index }}={{ item }};@empty E{{ loop.index }}@endforelse]{{ loop.index }};@endforeach";
    let result = Sword::default()
        .render_source("loops", source, &json!({"groups":[["a","b"],[]]}))
        .unwrap();
    assert_eq!(result, "0:1:True:False[0=a;1=b;]0;1:2:False:True[ E1]1;");
    assert!(
        Sword::default()
            .render_source(
                "empty",
                "@forelse(items as item)X@empty{{ loop.index }}@endforelse",
                &json!({"items":[]})
            )
            .is_err()
    );
}

#[test]
fn loop_fields_work_in_conditions_and_quoted_strings_stay_unchanged() {
    let source = "@foreach(items as item)@if(loop.index == 0 and loop.iteration == 1){{ 'loop.index' }}@endif@endforeach";
    assert_eq!(
        Sword::default()
            .render_source("loops", source, &json!({"items":[1]}))
            .unwrap(),
        "loop.index"
    );
}

#[test]
fn rewritten_loop_expression_preserves_following_error_location() {
    let source = "@foreach(items as item)\n{{ loop.index }} {{ item.missing }}\n@endforeach";
    let error = Sword::default()
        .render_source("loops", source, &json!({"items":[{}]}))
        .unwrap_err();
    assert!(error.to_string().contains("loops:2:"), "{error}");
    assert!(error.to_string().contains("column 21"), "{error}");
}

#[test]
fn loop_fields_outside_a_loop_read_caller_data() {
    let data = json!({"loop": {"index": 5, "iteration": 6, "index0": 9}, "items": [1]});
    let source = "{{ loop.index }}:{{ loop.iteration }}|@foreach(items as item){{ loop.index }}:{{ loop.iteration }}@endforeach|{{ loop.index }}";
    assert_eq!(
        Sword::default()
            .render_source("loops", source, &data)
            .unwrap(),
        "5:6|0:1|5"
    );
}

#[test]
fn included_views_see_the_enclosing_loop_metadata() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    assert_eq!(
        engine
            .render_source(
                "loops",
                "@foreach(items as item)@include('loops.position');@endforeach",
                &json!({"items": ["a", "b"]})
            )
            .unwrap(),
        "0/1;1/2;"
    );
}
