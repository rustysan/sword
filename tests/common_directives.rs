//! Tests for common directives.
use rust_avel_sword::Sword;
use serde_json::json;

#[test]
fn unless_and_boolean_attributes_follow_sword_truthiness() {
    let source = "@unless(active)<input @checked(flag) @selected(flag) @disabled(flag) @readonly(flag) @required(flag)>@endunless";
    let sword = Sword::default();
    assert_eq!(
        sword
            .render_source("form", source, &json!({"active":false,"flag":true}))
            .unwrap(),
        "<input checked selected disabled readonly required>"
    );
    assert_eq!(
        sword
            .render_source("form", source, &json!({"active":true,"flag":true}))
            .unwrap(),
        ""
    );
    assert_eq!(
        sword
            .render_source("form", source, &json!({"active":false,"flag":false}))
            .unwrap(),
        "<input     >"
    );
}

#[test]
fn isset_and_empty_check_missing_and_null() {
    let source = "@isset(value)yes@endisset@empty(value)empty@endempty";
    let sword = Sword::default();
    for data in [json!({}), json!({"value":null}), json!({"value":[]})] {
        let expected = if data.get("value").is_some_and(|v| !v.is_null()) {
            "yesempty"
        } else {
            "empty"
        };
        assert_eq!(
            sword.render_source("test", source, &data).unwrap(),
            expected
        );
    }
    assert_eq!(
        sword
            .render_source("test", source, &json!({"value":"ok"}))
            .unwrap(),
        "yes"
    );
}

#[test]
fn verbatim_and_escaped_echo_are_literal() {
    let sword = Sword::default();
    let source =
        "@{{ client.name }}|@verbatim<div>{{ nope }}</div>\n@if(nope)@endverbatim|{{ name }}";
    assert_eq!(
        sword
            .render_source("test", source, &json!({"name":"<Ada>"}))
            .unwrap(),
        "{{ client.name }}|<div>{{ nope }}</div>\n@if(nope)|&lt;Ada&gt;"
    );
}

#[test]
fn conditional_loop_control_uses_nearest_loop() {
    let source =
        "@foreach(items as item)@continue(item == 2)@break(item == 4){{ item }}@endforeach";
    assert_eq!(
        Sword::default()
            .render_source("loop", source, &json!({"items":[1,2,3,4,5]}))
            .unwrap(),
        "13"
    );
    assert!(
        Sword::default()
            .render_source("loop", "@break", &json!({}))
            .is_err()
    );
}

#[test]
fn named_slot_shorthand_renders_and_validates_closing_name() {
    use rust_avel_sword::Config;
    let root =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blade/sword");
    let sword = Sword::new(Config::builder().roots(vec![root]).build().unwrap());
    let source = "<x-panel><x-slot:header>Hi {{ name }}</x-slot:header>Body</x-panel>";
    let result = sword.render_source("page", source, &json!({"name":"<Ada>"}));
    let html = result.unwrap();
    assert!(html.contains("<aside>Hi &lt;Ada&gt;</aside>"), "{html}");
    assert!(html.contains("<div>Body</div>"), "{html}");
    let broken = "<x-panel><x-slot:header>Hi</x-slot:other></x-panel>";
    assert!(matches!(
        sword.render_source("page", broken, &json!({})),
        Err(rust_avel_sword::Error::Syntax { .. })
    ));
}

#[test]
fn attribute_directives_without_arguments_stay_text() {
    let sword = Sword::default();
    for source in [
        "me@required.dev",
        "a@checked b",
        "x@disabled",
        "{{ a }}@class",
        "@style",
    ] {
        assert_eq!(
            sword
                .render_source("text", source, &json!({"a": 1}))
                .unwrap(),
            source.replace("{{ a }}", "1")
        );
    }
}

#[test]
fn class_and_style_filter_conditions_and_escape_values() {
    let sword = Sword::default();
    let source = "<p @class(['a b', 'c' => on, 'd' => off, 'e,f' => on]) @style(['x: 1', 'y: 2;' => on, 'z: 3' => off])>";
    assert_eq!(
        sword
            .render_source("css", source, &json!({"on": true, "off": false}))
            .unwrap(),
        "<p class=\"a b c e,f\" style=\"x: 1; y: 2;\">"
    );
    assert_eq!(
        sword
            .render_source("css", "@class(['q\"<' => on])", &json!({"on": true}))
            .unwrap(),
        "class=\"q&quot;&lt;\""
    );
    assert_eq!(
        sword
            .render_source("css", "@class([])", &json!({}))
            .unwrap(),
        "class=\"\""
    );
}

#[test]
fn malformed_class_and_style_lists_are_syntax_errors() {
    use rust_avel_sword::Error;
    let sword = Sword::default();
    for source in [
        "@class('a')",
        "@class([a])",
        "@class(['a' 'b'])",
        "@class(['a' => ])",
        "@class(['a' => f(x)])",
        "@style(['a' => 1, ''])",
        "@class(['a\\'b'])",
        "@class(['a'",
    ] {
        assert!(
            matches!(
                sword.render_source("bad", source, &json!({"x": 1})),
                Err(Error::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn class_condition_errors_keep_the_original_line() {
    use rust_avel_sword::Error;
    let error = Sword::default()
        .render_source("css", "<p>\n<i @class(['a' => missing])>", &json!({}))
        .unwrap_err();
    assert!(matches!(error, Error::Render { line: 2, .. }), "{error}");
}

#[test]
fn raw_output_and_whitespace_control_are_syntax_errors() {
    use rust_avel_sword::Error;
    let sword = Sword::default();
    for (source, line, column) in [
        ("{!! html !!}", 1, 1),
        ("a\n  {!! html !!}", 2, 3),
        ("a  {{- x }}", 1, 4),
        ("{{+ x }}", 1, 1),
        ("{{ x -}}", 1, 6),
        ("{{ x +}}", 1, 6),
    ] {
        match sword.render_source("trim", source, &json!({"x": 1, "html": "<b>"})) {
            Err(Error::Syntax {
                line: l, column: c, ..
            }) => assert_eq!((l, c), (line, column), "{source}"),
            other => panic!("{source}: {other:?}"),
        }
    }
}

#[test]
fn spaced_minus_comments_and_literals_are_unaffected() {
    let sword = Sword::default();
    let data = json!({"x": 3});
    assert_eq!(
        sword
            .render_source(
                "ok",
                "{{ -x }}|{{ x - 1 }}|{{-- note --}}|@{{ {!! }}|@verbatim{!! a !!}@endverbatim",
                &data
            )
            .unwrap(),
        "-3|2||{{ {!! }}|{!! a !!}"
    );
}
