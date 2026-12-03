//! Tests for blade compat.
use rust_avel_sword::{Config, Sword};
use serde_json::{Value, json};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blade")
}

#[test]
fn blade_reference_cases_match_byte_for_byte() {
    let base = root();
    let sword = Sword::new(
        Config::builder()
            .roots(vec![base.join("sword")])
            .build()
            .unwrap(),
    );
    let cases: [(&str, Value); 28] = [
        (
            "page",
            json!({"customer":"<Ada>","title":"Caller title","level":"urgent"}),
        ),
        (
            "access",
            json!({"post":{"id":7},"rows":[{"id":7},{"id":8}],"auth":rust_avel_sword::AuthContext::authenticated().guard("admin",false).guard("api",true).ability("create",true).ability("purge",false).ability_for("update",7,true).ability_for("update",8,false)}),
        ),
        ("stacks-depth", json!({})),
        ("stacks-page", json!({"name":"<Ada>","show":false})),
        ("stacks-order", json!({})),
        ("stacks-nested", json!({})),
        (
            "common-directives",
            json!({"active":false,"flag":true,"value":"yes","empty":[],"items":[1,2,3,4]}),
        ),
        ("slot-shorthand", json!({"name":"<Ada>"})),
        ("class-style", json!({"bold":true,"error":false})),
        (
            "switch",
            json!({"rows":[1,2,3,"x",5,9],"mode":"a","skip":false}),
        ),
        ("loops", json!({"groups":[["a","b"],[]]})),
        (
            "bags",
            json!({"errors":{"email":["<register>"]},"form_errors":{"login":{"email":["<login>"]}}}),
        ),
        ("defaults", json!({})),
        ("overrides", json!({"level":"warning"})),
        ("attributes", json!({"id":"caller\"<&"})),
        ("untaken", json!({"show":false})),
        (
            "dynamic",
            json!({"kind":"badge","who":"<Ada>","tone":"hot","nested":"forms.field","kinds":["badge","forms.field"]}),
        ),
        ("aware", json!({})),
        ("loops-meta", json!({"rows":[["a","b"],[],["c"]]})),
        ("fragments", json!({"items":["<a>","b"],"name":"<N>"})),
        ("stack-family", json!({})),
        ("stack-family-page", json!({})),
        (
            "sections",
            json!({"name":"<N>","foot":true,"fallback":"<fb>"}),
        ),
        ("sections-plain", json!({"foot":false,"fallback":"fb"})),
        (
            "includes",
            json!({"title":"<T>","name":"<N>","on":true,"rows":{"x":"one","y":"<two>"},"list":["a","<b>"],"blank":[]}),
        ),
        ("layout", json!({"customer":"<Ada>"})),
        ("scope", json!({"title":"Caller <title>"})),
        (
            "expression-parity",
            json!({"off":false,"nothing":null,"zero":0,"empty":"","items":[],"yes":true,"text":"hello","full":[1],"one":1}),
        ),
    ];
    for (name, data) in cases {
        let actual = sword
            .render(name, &data)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let expected =
            std::fs::read_to_string(base.join("expected").join(format!("{name}.html"))).unwrap();
        assert_eq!(actual, expected, "case {name}");
    }
}

#[test]
fn zero_string_truthiness_is_an_intentional_blade_difference() {
    let base = root();
    let sword = Sword::new(
        Config::builder()
            .roots(vec![base.join("sword")])
            .build()
            .unwrap(),
    );
    let actual = sword
        .render("expression-zero-string", &json!({"value":"0"}))
        .unwrap();
    let blade = std::fs::read_to_string(base.join("expected/expression-zero-string.html")).unwrap();
    assert_eq!(blade, "<b>F</b>");
    assert_eq!(actual, "<b>T</b>");
}

#[test]
fn object_truthiness_and_mixed_equality_are_intentional_blade_differences() {
    let base = root();
    let sword = Sword::new(
        Config::builder()
            .roots(vec![base.join("sword")])
            .build()
            .unwrap(),
    );
    for (name, data, blade_expected, sword_expected) in [
        (
            "expression-empty-object",
            json!({"value":{}}),
            "<b>T</b>",
            "<b>F</b>",
        ),
        (
            "expression-mixed-equality",
            json!({"one":1,"text":"1","nothing":null,"off":false}),
            "<b>T</b><b>T</b>",
            "<b>F</b><b>F</b>",
        ),
    ] {
        let blade =
            std::fs::read_to_string(base.join("expected").join(format!("{name}.html"))).unwrap();
        assert_eq!(blade, blade_expected);
        assert_eq!(sword.render(name, &data).unwrap(), sword_expected);
    }
}

#[test]
fn fragments_match_blade_byte_for_byte() {
    let base = root();
    let sword = Sword::new(
        Config::builder()
            .roots(vec![base.join("sword")])
            .build()
            .unwrap(),
    );
    let data = json!({"items":["<a>","b"],"name":"<N>"});
    for fragment in ["list", "card", "inner", "repeat"] {
        let actual = sword.render_fragment("fragments", fragment, &data).unwrap();
        let expected = std::fs::read_to_string(
            base.join("expected")
                .join(format!("fragments-{fragment}.html")),
        )
        .unwrap();
        assert_eq!(actual, expected, "fragment {fragment}");
    }
}
