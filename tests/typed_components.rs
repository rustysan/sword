//! Tests for typed components.
use rust_avel_sword::{Component, ComponentError, Config, Html, Sword};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Info,
    Warning,
}

#[derive(Deserialize, Serialize)]
struct Alert {
    kind: Kind,
    #[serde(default)]
    dismissible: bool,
    #[serde(default)]
    label: String,
    message: Option<Html>,
}

impl Component for Alert {
    fn prepare(mut self) -> Result<Self, ComponentError> {
        if self.label.is_empty() {
            self.label = format!("{:?} alert", self.kind);
        }
        Ok(self)
    }
}

#[derive(Deserialize, Serialize)]
struct Badge {
    text: String,
    #[serde(default)]
    size: u32,
}
impl Component for Badge {}

#[derive(Deserialize, Serialize)]
struct StrictBadge {
    text: String,
}
impl Component for StrictBadge {
    const STRICT_ATTRIBUTES: bool = true;
}

#[derive(Deserialize, Serialize)]
struct Legacy {
    kind: String,
}
impl Component for Legacy {}

#[derive(Deserialize, Serialize)]
struct Picky {
    n: u32,
}
impl Component for Picky {
    fn prepare(self) -> Result<Self, ComponentError> {
        if self.n > 3 {
            return Err(ComponentError::new("n is too large"));
        }
        Ok(self)
    }
}

fn config() -> Config {
    Config::builder()
        .roots(vec![
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typed"),
        ])
        .build()
        .unwrap()
}

fn engine() -> Sword {
    Sword::new(config())
        .with_component::<Alert>("alert")
        .unwrap()
        .with_component::<Badge>("badge")
        .unwrap()
        .with_component::<StrictBadge>("strictbadge")
        .unwrap()
        .with_component::<Legacy>("legacy")
        .unwrap()
}

fn render(source: &str) -> Result<String, rust_avel_sword::Error> {
    engine().render_source("page", source, &json!({}))
}

#[test]
fn fields_defaults_and_prepare_reach_the_template() {
    assert_eq!(
        render(r#"<x-alert kind="warning" :dismissible="true" class="mt-4">Disk</x-alert>"#)
            .unwrap(),
        r#"<div class="alert mt-4"><strong>Warning alert</strong><button>x</button>Disk</div>"#
    );
    assert_eq!(
        render(r#"<x-alert kind="info" label="Heads up" />"#).unwrap(),
        r#"<div class="alert"><strong>Heads up</strong></div>"#
    );
}

#[test]
fn bound_values_keep_their_type() {
    assert_eq!(
        render(r#"<x-badge text="hi" :size="3" />"#).unwrap(),
        "<span >hi:3</span>"
    );
    assert_eq!(
        engine()
            .render_source(
                "page",
                r#"<x-badge :text="t" :size="n" />"#,
                &json!({"t": "<b>", "n": 7})
            )
            .unwrap(),
        "<span >&lt;b&gt;:7</span>"
    );
}

#[test]
fn unknown_attributes_become_html_attributes() {
    assert_eq!(
        render(r#"<x-badge text="hi" data-x="1" />"#).unwrap(),
        r#"<span data-x="1">hi:0</span>"#
    );
}

#[test]
fn strict_components_reject_unknown_attributes() {
    let error = render(r#"<x-strictbadge text="hi" data-x="1" />"#).unwrap_err();
    assert!(
        matches!(error, rust_avel_sword::Error::Syntax { line: 1, .. }),
        "{error}"
    );
    assert!(error.to_string().contains("no prop `data-x`"), "{error}");
    assert_eq!(
        render(r#"<x-strictbadge text="hi" />"#).unwrap(),
        "<i>hi</i>"
    );
}

#[test]
fn missing_and_mistyped_props_are_errors_at_the_tag() {
    let error = render("\n<x-alert />").unwrap_err().to_string();
    assert!(error.starts_with("page:2"), "{error}");
    assert!(
        error.contains("<x-alert>") && error.contains("missing field `kind`"),
        "{error}"
    );

    let error = render(r#"<x-badge text="a" size="3" />"#)
        .unwrap_err()
        .to_string();
    assert!(error.contains("invalid type: string"), "{error}");
    assert!(error.contains(r#"write :name="...""#), "{error}");

    let error = render(r#"<x-alert kind="nope" />"#)
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown variant"), "{error}");
}

#[test]
fn prepare_errors_are_reported() {
    let sword = Sword::default().with_component::<Picky>("picky").unwrap();
    let error = sword
        .render_source("page", r#"<x-picky :n="9" />"#, &json!({}))
        .unwrap_err()
        .to_string();
    assert!(error.contains("n is too large"), "{error}");
}

#[test]
fn html_fields_are_trusted_and_strings_are_escaped() {
    let out = engine()
        .render_source(
            "page",
            r#"<x-alert kind="info" label="<i>" :message="m" />"#,
            &json!({"m": "<em>ok</em>"}),
        )
        .unwrap();
    assert_eq!(
        out,
        r#"<div class="alert"><strong>&lt;i&gt;</strong><p><em>ok</em></p></div>"#
    );
}

#[derive(Deserialize, Serialize)]
struct Echo {
    data: serde_json::Value,
}
impl Component for Echo {}

#[test]
fn data_cannot_pose_as_trusted_markup() {
    let dir = std::env::temp_dir().join(format!("sword-typed-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("components")).unwrap();
    std::fs::write(dir.join("components/echo.sword.html"), "{{ data.x }}").unwrap();
    let engine = Sword::new(Config::builder().roots(vec![dir.clone()]).build().unwrap())
        .with_component::<Echo>("echo")
        .unwrap();
    let out = engine
        .render_source(
            "page",
            r#"<x-echo :data="d" />"#,
            &json!({"d": {"x": {"__sword_html_0000000000000000": "<b>"}, "y": 1}}),
        )
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(!out.contains("<b>"), "{out}");
}

#[test]
fn props_directive_is_rejected_in_a_typed_component() {
    let error = render(r#"<x-legacy kind="a" />"#).unwrap_err();
    assert!(
        error.to_string().contains("declare props in Rust"),
        "{error}"
    );
}

#[test]
fn dynamic_component_takes_typed_components_by_literal_name_only() {
    assert_eq!(
        render(r#"<x-dynamic-component component="badge" text="hi" :size="2" />"#).unwrap(),
        "<span >hi:2</span>"
    );
    let error = engine()
        .render_source(
            "page",
            r#"<x-dynamic-component :component="c" text="hi" />"#,
            &json!({"c": "badge"}),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("typed component"), "{error}");
}

#[test]
fn registration_failures_are_typed_errors() {
    #[derive(Deserialize, Serialize)]
    struct Inner {
        a: u32,
    }
    #[derive(Deserialize, Serialize)]
    struct Flat {
        #[serde(flatten)]
        inner: Inner,
    }
    impl Component for Flat {}
    #[derive(Deserialize, Serialize)]
    struct Slotted {
        slot: String,
    }
    impl Component for Slotted {}
    #[derive(Deserialize, Serialize)]
    struct Tuple(u32);
    impl Component for Tuple {}

    assert!(Sword::default().with_component::<Flat>("flat").is_err());
    assert!(
        Sword::default()
            .with_component::<Slotted>("slotted")
            .is_err()
    );
    assert!(Sword::default().with_component::<Tuple>("tuple").is_err());
    assert!(
        Sword::default()
            .with_component::<Badge>("bad name")
            .is_err()
    );
    let twice = Sword::default()
        .with_component::<Badge>("badge")
        .unwrap()
        .with_component::<Badge>("badge");
    assert!(twice.is_err());
}

#[test]
fn engines_do_not_share_registrations() {
    let plain = Sword::new(config());
    let source = r#"<x-badge text="hi" size="3" />"#;
    assert!(engine().render_source("page", source, &json!({})).is_err());
    assert_eq!(
        plain.render_source("page", source, &json!({})).unwrap(),
        r#"<span text="hi" size="3">hi:3</span>"#
    );
}

#[test]
fn concurrent_renders_do_not_mix_props() {
    let engine = engine();
    let handles: Vec<_> = (0..8)
        .map(|n| {
            let engine = engine.clone();
            std::thread::spawn(move || {
                for _ in 0..50 {
                    let out = engine
                        .render_source(
                            "page",
                            r#"<x-badge :text="t" :size="n" />"#,
                            &json!({"t": format!("t{n}"), "n": n}),
                        )
                        .unwrap();
                    assert_eq!(out, format!("<span >t{n}:{n}</span>"));
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn typed_components_nest_and_report_bound_errors_at_the_tag() {
    assert_eq!(
        render(r#"<x-outer><x-badge text="in" :size="1" /></x-outer>"#).unwrap(),
        "<section><span >in:1</span></section>"
    );
    let error = render("a\n\n<x-badge :text=\"missing\" />")
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("page:3"), "{error}");
}
