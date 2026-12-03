//! Tests for dynamic components.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;
use std::path::PathBuf;

fn engine() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blade/sword"),
            ])
            .build()
            .unwrap(),
    )
}

fn render(source: &str, data: serde_json::Value) -> Result<String, Error> {
    engine().render_source("page", source, &data)
}

#[test]
fn named_slots_work_on_a_dynamic_component() {
    let output = render(
        "<x-dynamic-component :component=\"kind\"><x-slot name=\"header\">H</x-slot>B</x-dynamic-component>",
        json!({"kind": "panel"}),
    )
    .unwrap();
    assert!(output.contains("<aside>H</aside><div>B</div>"), "{output}");
}

#[test]
fn nested_dynamic_components_keep_their_own_names() {
    let output = render(
        "<x-dynamic-component :component=\"outer\" color=\"a\"><x-dynamic-component :component=\"inner\">x</x-dynamic-component><x-menu.item>i</x-menu.item></x-dynamic-component>",
        json!({"outer": "menu", "inner": "badge"}),
    )
    .unwrap();
    assert_eq!(
        output,
        "<ul class=\"a\"><span class=\"badge\">info:x</span><li class=\"a\" size=\"none\" all=\"no\">i</li></ul>"
    );
}

#[test]
fn aware_sees_a_dynamic_parent() {
    let output = render(
        "<x-dynamic-component component=\"menu\" color=\"blue\"><x-menu.item>i</x-menu.item></x-dynamic-component>",
        json!({}),
    )
    .unwrap();
    assert!(output.contains("<li class=\"blue\""), "{output}");
}

#[test]
fn names_that_could_reach_other_views_are_rejected() {
    for name in [
        json!("../secret"),
        json!("a/b"),
        json!("a b"),
        json!(""),
        json!("a..b"),
        json!(".a"),
        json!(5),
        json!(null),
        json!(["badge"]),
    ] {
        let error = render(
            "<x-dynamic-component :component=\"name\" />",
            json!({"name": name.clone()}),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("dynamic component name"), "{name}: {error}");
    }
}

#[test]
fn only_components_can_be_reached() {
    // `layouts.frame` exists as a view, but it is looked up as `components.layouts.frame`.
    let error = render(
        "<x-dynamic-component :component=\"name\" />",
        json!({"name": "layouts.frame"}),
    )
    .unwrap_err();
    assert!(
        matches!(&error, Error::NotFound(name) if name == "components.layouts.frame"),
        "{error:?}"
    );
}

#[test]
fn an_undefined_name_is_an_error_not_an_empty_component() {
    assert!(render("<x-dynamic-component :component=\"missing\" />", json!({})).is_err());
}

#[test]
fn the_component_attribute_is_required_on_a_dynamic_component() {
    let error = render("<x-dynamic-component tone=\"x\" />", json!({})).unwrap_err();
    assert!(
        error.to_string().contains("requires a component attribute"),
        "{error}"
    );
}

#[test]
fn other_components_keep_a_component_attribute_as_an_ordinary_prop() {
    assert_eq!(
        render("<x-badge component=\"x\" />", json!({})).unwrap(),
        "<span class=\"badge\" component=\"x\">info:</span>"
    );
}

#[test]
fn a_dynamic_self_inclusion_hits_the_cycle_check() {
    let error = render("<x-loop-self />", json!({})).unwrap_err();
    assert!(matches!(error, Error::Cycle(_)), "{error:?}");
}

#[test]
fn errors_name_the_chosen_component_and_the_call_site() {
    let error = render(
        "\n  <x-dynamic-component component=\"broken\" />",
        json!({}),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("components.broken:1"), "{error}");
    assert!(error.contains("page:2:3"), "{error}");
}

#[test]
fn a_closing_tag_must_match_the_dynamic_tag() {
    let error = render(
        "<x-dynamic-component component=\"badge\">x</x-badge>",
        json!({}),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("mismatched component closing tag"),
        "{error}"
    );
}
