//! Tests for ranges.
use rust_avel_sword::{Error, Sword};
use serde_json::json;

fn render(source: &str, data: serde_json::Value) -> Result<String, Error> {
    Sword::default().render_source("page", source, &data)
}

fn ok(source: &str, data: serde_json::Value) -> String {
    render(source, data).unwrap()
}

#[test]
fn exclusive_and_inclusive_ranges() {
    assert_eq!(
        ok("@foreach(0..3 as i){{ i }},@endforeach", json!({})),
        "0,1,2,"
    );
    assert_eq!(
        ok("@foreach(1..=3 as i){{ i }},@endforeach", json!({})),
        "1,2,3,"
    );
}

#[test]
fn bounds_are_expressions() {
    assert_eq!(
        ok("@foreach(1..n - 1 as i){{ i }}@endforeach", json!({"n": 5})),
        "123"
    );
    assert_eq!(
        ok(
            "@foreach(a.b..=a.c as i){{ i }}@endforeach",
            json!({"a": {"b": 2, "c": 4}})
        ),
        "234"
    );
    assert_eq!(
        ok("@foreach(-2..1 as i){{ i }},@endforeach", json!({})),
        "-2,-1,0,"
    );
}

#[test]
fn reversed_and_empty_ranges_are_empty() {
    assert_eq!(ok("@foreach(5..2 as i){{ i }}@endforeach", json!({})), "");
    assert_eq!(
        ok(
            "@forelse(3..3 as i){{ i }}@empty none @endforelse",
            json!({})
        ),
        " none "
    );
    assert_eq!(
        ok(
            "@forelse(0..2 as i){{ i }}@empty none @endforelse",
            json!({})
        ),
        "01"
    );
}

#[test]
fn loop_metadata_works_on_ranges() {
    assert_eq!(
        ok(
            "@foreach(0..3 as i){{ loop.iteration }}/{{ loop.count }}@if(loop.last)!@endif @endforeach",
            json!({})
        ),
        "1/3 2/3 3/3! "
    );
    assert_eq!(
        ok(
            "@foreach(0..2 as a)@foreach(0..2 as b){{ loop.parent.index }}{{ b }} @endforeach@endforeach",
            json!({})
        ),
        "00 01 10 11 "
    );
}

#[test]
fn break_and_continue() {
    assert_eq!(
        ok(
            "@foreach(0..10 as i)@continue(i == 1)@break(i == 4){{ i }}@endforeach",
            json!({})
        ),
        "023"
    );
}

#[test]
fn each_accepts_a_range() {
    let dir = std::env::temp_dir().join(format!("sword-ranges-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("v.sword.html"), "[{{ n }}]").unwrap();
    let engine = Sword::new(
        rust_avel_sword::Config::builder()
            .roots(vec![dir.clone()])
            .build()
            .unwrap(),
    );
    let out = engine
        .render_source("page", "@each('v', 1..=3, 'n')", &json!({}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(out, "[1][2][3]");
}

#[test]
fn text_that_is_not_a_range_is_unchanged() {
    assert_eq!(
        ok(
            "@foreach(a.b as i){{ i }}@endforeach",
            json!({"a": {"b": [1, 2]}})
        ),
        "12"
    );
    assert_eq!(
        ok("@foreach(['a..b'] as i){{ i }}@endforeach", json!({})),
        "a..b"
    );
}

#[test]
fn oversized_range_is_refused() {
    assert!(render("@foreach(0..1000000 as i){{ i }}@endforeach", json!({})).is_err());
}

#[test]
fn non_integer_bounds_are_errors() {
    assert!(render("@foreach(0..n as i){{ i }}@endforeach", json!({"n": "x"})).is_err());
}

#[test]
fn malformed_ranges_are_syntax_errors() {
    for source in [
        "@foreach(1...3 as i)x@endforeach",
        "@foreach(1..2..3 as i)x@endforeach",
        "@foreach(..5 as i)x@endforeach",
        "@foreach(0.. as i)x@endforeach",
        "@foreach(0..=..3 as i)x@endforeach",
    ] {
        assert!(
            matches!(render(source, json!({})), Err(Error::Syntax { .. })),
            "{source}"
        );
    }
}
