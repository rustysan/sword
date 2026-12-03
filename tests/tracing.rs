//! Tests for tracing.
use rust_avel_sword::{Config, Sword};
use serde_json::json;
use std::{
    fmt::Debug,
    sync::{Arc, Mutex},
};
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
    span::Attributes,
};
use tracing_subscriber::{Layer, layer::Context, layer::SubscriberExt, registry::LookupSpan};

/// Field names Sword may emit. Anything else fails the test.
const ALLOWED: &[&str] = &[
    "view",
    "source",
    "bytes",
    "elapsed_us",
    "error",
    "cache",
    "hit",
    "found",
    "message",
];

#[derive(Debug, Clone)]
struct Record {
    name: String,
    fields: Vec<(String, String)>,
}

impl Record {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Default)]
struct Fields(Vec<(String, String)>);

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0.push((field.name().to_owned(), format!("{value:?}")));
    }
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<Record>>>);

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Capture {
    fn on_new_span(&self, attrs: &Attributes<'_>, _: &tracing::span::Id, _: Context<'_, S>) {
        let mut fields = Fields::default();
        attrs.record(&mut fields);
        self.0.lock().unwrap().push(Record {
            name: attrs.metadata().name().to_owned(),
            fields: fields.0,
        });
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        self.0.lock().unwrap().push(Record {
            name: "event".to_owned(),
            fields: fields.0,
        });
    }
}

fn capture(run: impl FnOnce()) -> Vec<Record> {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::registry().with(capture.clone());
    tracing::subscriber::with_default(subscriber, run);
    capture.0.lock().unwrap().clone()
}

fn views() -> Sword {
    Sword::new(
        Config::builder()
            .root(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"))
            .build()
            .unwrap(),
    )
}

fn message(record: &Record) -> &str {
    record.field("message").unwrap_or_default()
}

#[test]
fn render_span_and_outcome_carry_only_allowlisted_fields() {
    let records = capture(|| {
        Sword::default()
            .render_source(
                "orders",
                "{{ password }} TEMPLATE-SECRET",
                &json!({"password": "DATA-SECRET"}),
            )
            .unwrap();
    });
    let span = records.iter().find(|r| r.name == "sword.render").unwrap();
    assert_eq!(span.field("view"), Some("\"orders\""));
    assert_eq!(span.field("source"), Some("\"string\""));
    let finished = records
        .iter()
        .find(|r| message(r).contains("render finished"))
        .unwrap();
    assert!(finished.field("bytes").is_some());
    assert!(finished.field("elapsed_us").is_some());
    for record in &records {
        for (name, value) in &record.fields {
            assert!(ALLOWED.contains(&name.as_str()), "unexpected field {name}");
            assert!(!value.contains("DATA-SECRET"), "{name}={value}");
            assert!(!value.contains("TEMPLATE-SECRET"), "{name}={value}");
        }
    }
}

#[test]
fn failures_log_a_kind_and_never_the_error_text() {
    let records = capture(|| {
        let sword = Sword::default();
        sword
            .render_source("bad", "{{ leaked_name }}", &json!({}))
            .unwrap_err();
        sword
            .render_source("syntax", "@if(", &json!({}))
            .unwrap_err();
        sword.render("not.there", &json!({})).unwrap_err();
        sword.render("../escape", &json!({})).unwrap_err();
    });
    let kinds: Vec<_> = records.iter().filter_map(|r| r.field("error")).collect();
    assert_eq!(
        kinds,
        [
            "\"render\"",
            "\"syntax\"",
            "\"not_found\"",
            "\"invalid_name\""
        ]
    );
    for record in &records {
        for (name, value) in &record.fields {
            assert!(ALLOWED.contains(&name.as_str()), "unexpected field {name}");
            assert!(!value.contains("leaked_name"), "{name}={value}");
        }
    }
}

#[test]
fn file_renders_are_tagged_and_report_cache_hits() {
    let sword = views();
    let records = capture(|| {
        for _ in 0..2 {
            sword
                .render_source("page", "<x-button>OK</x-button>", &json!({}))
                .unwrap();
        }
    });
    let cache: Vec<_> = records
        .iter()
        .filter(|r| {
            r.field("cache") == Some("\"translation\"") && r.field("view") == Some("\"page\"")
        })
        .map(|r| r.field("hit").unwrap())
        .collect();
    assert_eq!(cache, ["false", "true"]);
    let root: Vec<_> = records
        .iter()
        .filter(|r| r.field("cache") == Some("\"root\""))
        .map(|r| r.field("hit").unwrap())
        .collect();
    assert_eq!(root, ["false", "true"]);
    let dependency = records
        .iter()
        .find(|r| message(r).contains("dependency lookup"))
        .unwrap();
    assert_eq!(dependency.field("view"), Some("\"components.button\""));
    assert_eq!(dependency.field("found"), Some("true"));
}

#[test]
fn missing_dependencies_are_reported_as_not_found() {
    let records = capture(|| {
        views()
            .render_source("page", "@include('nope')", &json!({}))
            .unwrap_err();
    });
    let dependency = records
        .iter()
        .find(|r| message(r).contains("dependency lookup"))
        .unwrap();
    assert_eq!(dependency.field("found"), Some("false"));
}

#[test]
fn file_render_span_marks_its_source() {
    let records = capture(|| {
        views().render("orders.index", &json!({"orders": []})).ok();
    });
    let span = records.iter().find(|r| r.name == "sword.render").unwrap();
    assert_eq!(span.field("source"), Some("\"file\""));
    assert_eq!(span.field("view"), Some("\"orders.index\""));
}

#[test]
fn concurrent_renders_do_not_mix_records() {
    let threads: Vec<_> = (0..4)
        .map(|n| {
            std::thread::spawn(move || {
                let name = format!("view{n}");
                let records = capture(|| {
                    Sword::default()
                        .render_source(&name, "x", &json!({}))
                        .unwrap();
                });
                let spans: Vec<_> = records
                    .iter()
                    .filter(|r| r.name == "sword.render")
                    .collect();
                assert_eq!(spans.len(), 1);
                assert_eq!(spans[0].field("view"), Some(format!("{name:?}").as_str()));
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}
