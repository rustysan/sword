//! Tests for switch.
use rust_avel_sword::{Error, Sword};
use serde_json::{Value, json};

fn render(source: &str, data: Value) -> Result<String, Error> {
    Sword::default().render_source("switch", source, &data)
}

#[test]
fn matching_case_default_and_no_match() {
    let source = "@switch(x)@case(1)one@break@case('b')bee@break@default other@endswitch";
    assert_eq!(render(source, json!({"x": 1})).unwrap(), "one");
    assert_eq!(render(source, json!({"x": "b"})).unwrap(), "bee");
    assert_eq!(render(source, json!({"x": 7})).unwrap(), " other");
    let no_default = "[@switch(x)@case(1)one@break@endswitch]";
    assert_eq!(render(no_default, json!({"x": 2})).unwrap(), "[]");
}

#[test]
fn cases_fall_through_until_a_break() {
    let source = "@switch(x)@case(1)a@case(2)b@break@case(3)c@default d@endswitch";
    assert_eq!(render(source, json!({"x": 1})).unwrap(), "ab");
    assert_eq!(render(source, json!({"x": 2})).unwrap(), "b");
    assert_eq!(render(source, json!({"x": 3})).unwrap(), "c d");
    assert_eq!(render(source, json!({"x": 4})).unwrap(), " d");
}

#[test]
fn case_comparison_uses_sword_equality() {
    let source = "@switch(x)@case(1)number@break@default text@endswitch";
    assert_eq!(render(source, json!({"x": "1"})).unwrap(), " text");
    assert_eq!(render(source, json!({"x": 1})).unwrap(), "number");
}

#[test]
fn conditional_break_skips_the_rest_only_when_true() {
    let source = "@switch(1)@case(1)A@break(stop)B@endswitch";
    assert_eq!(render(source, json!({"stop": true})).unwrap(), "A");
    assert_eq!(render(source, json!({"stop": false})).unwrap(), "AB");
}

#[test]
fn nested_switches_and_loops_use_the_nearest_break() {
    let nested = "@switch(a)@case(1)[@switch(b)@case(1)x@break@case(2)y@break@endswitch]z@break@case(2)two@endswitch";
    assert_eq!(render(nested, json!({"a": 1, "b": 2})).unwrap(), "[y]z");
    assert_eq!(render(nested, json!({"a": 2, "b": 2})).unwrap(), "two");
    let looped = "@switch(a)@case(1)@foreach(items as item){{ item }}@break(item == 2)@endforeach!@break@case(2)no@endswitch";
    assert_eq!(
        render(looped, json!({"a": 1, "items": [1, 2, 3]})).unwrap(),
        "12!"
    );
}

#[test]
fn continue_in_a_switch_continues_the_enclosing_loop() {
    // PHP treats `continue` in a switch like `break`; Sword continues the loop.
    let source = "@foreach(items as item)@switch(item)@case(2)@continue@default{{ item }}@endswitch,@endforeach";
    assert_eq!(render(source, json!({"items": [1, 2, 3]})).unwrap(), "1,3,");
}

#[test]
fn loop_metadata_is_visible_inside_a_switch() {
    let source = "@foreach(items as item)@switch(item)@default{{ loop.index }}{{ loop.first }}{{ loop.last }}|@endswitch@endforeach";
    assert_eq!(
        render(source, json!({"items": [7, 8]})).unwrap(),
        "0TrueFalse|1FalseTrue|"
    );
}

#[test]
fn whitespace_before_the_first_case_is_dropped() {
    assert_eq!(
        render("a@switch(x)  \n  @case(1)B@endswitch c", json!({"x": 1})).unwrap(),
        "aB c"
    );
    assert_eq!(
        render("a@switch(x) @endswitch b", json!({"x": 1})).unwrap(),
        "a b"
    );
}

#[test]
fn names_glued_to_words_stay_text() {
    for source in [
        "me@default.org",
        "a@endswitch.com",
        "me@switch.com",
        "q@case.org",
        "@switch",
        "@case",
    ] {
        assert_eq!(render(source, json!({})).unwrap(), source);
    }
}

#[test]
fn malformed_switches_are_syntax_errors() {
    for source in [
        "@case(1)",
        "@default",
        "@endswitch",
        "@switch(x)@case(1)",
        "@switch(x)text@case(1)@endswitch",
        "@switch(x)@endif",
        "@switch(x)@default a@case(1)b@endswitch",
        "@switch(x)@default a@default b@endswitch",
        "@switch(x)@break@case(1)@endswitch",
        "@switch(x)@case(1)@if(y)@break@endif@endswitch",
        "@switch(x)@case(1)@if(y)@case(2)@endif@endswitch",
        "@switch x@case(1)@endswitch",
        "@switch(f(x))@case(1)@endswitch",
        "@switch(x)@case(g(1))@endswitch",
        "@switch(x)@case@endswitch",
        "@continue",
        "@switch(x)@case(1)@continue@endswitch",
    ] {
        assert!(
            matches!(
                render(source, json!({"x": 1, "y": true})),
                Err(Error::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn case_expression_errors_keep_the_original_line() {
    let error = render(
        "@switch(x)\n@case(1)a@break\n@case(missing)b\n@endswitch",
        json!({"x": 2}),
    )
    .unwrap_err();
    assert!(matches!(error, Error::Render { line: 3, .. }), "{error}");
}

#[test]
fn switch_state_is_isolated_between_renders_and_repeated_switches() {
    let source =
        "@foreach(items as item)@switch(item)@case(1)one@break@default other@endswitch|@endforeach";
    let sword = Sword::default();
    for _ in 0..2 {
        assert_eq!(
            sword
                .render_source("loop", source, &json!({"items": [1, 2, 1]}))
                .unwrap(),
            "one| other|one|"
        );
    }
}
