use rust_avel_sword::{Config, Sword};
use serde_json::{Value, json};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blade")
}

#[test]
fn blade_reference_cases_match_byte_for_byte() {
    let base = root();
    let sword = Sword::new(Config {
        roots: vec![base.join("sword")],
    });
    let cases: [(&str, Value); 7] = [
        (
            "page",
            json!({"customer":"<Ada>","title":"Caller title","level":"urgent"}),
        ),
        ("defaults", json!({})),
        ("overrides", json!({"level":"warning"})),
        ("attributes", json!({"id":"caller\"<&"})),
        ("untaken", json!({"show":false})),
        ("layout", json!({"customer":"<Ada>"})),
        ("scope", json!({"title":"Caller <title>"})),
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
