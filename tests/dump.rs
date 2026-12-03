//! Tests for dump.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;

fn engine(environment: &str, enabled: bool) -> Sword {
    let builder = Config::builder().environment(environment);
    #[cfg(feature = "dump")]
    let builder = builder.dump(enabled);
    #[cfg(not(feature = "dump"))]
    let _ = enabled;
    Sword::new(builder.build().unwrap())
}

fn data() -> serde_json::Value {
    json!({"user": {"id": 7, "name": "<Ada>", "password": "hunter2", "roles": ["a", "b"]}, "n": 3})
}

#[test]
fn dd_is_always_a_syntax_error() {
    let error = engine("local", true)
        .render_source("page", "@dd(user)", &data())
        .unwrap_err();
    assert!(matches!(error, Error::Syntax { .. }), "{error}");
    assert!(error.to_string().contains("use @dump"), "{error}");
}

#[test]
fn dump_is_validated_everywhere() {
    for source in ["@dump()", "@dump(a, b, c)", "@dump(f(x))"] {
        assert!(
            matches!(
                engine("local", true).render_source("page", source, &data()),
                Err(Error::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn dump_never_renders_outside_a_development_environment_or_when_disabled() {
    // `missing.x` is an error when evaluated, so the argument must not be evaluated.
    for (environment, enabled) in [("production", true), ("staging", true), ("local", false)] {
        let out = engine(environment, enabled)
            .render_source("page", "a@dump(missing.x)b", &data())
            .unwrap();
        assert_eq!(out, "ab", "{environment} {enabled}");
    }
}

#[cfg(not(feature = "dump"))]
#[test]
fn without_the_feature_dump_is_compiled_out() {
    let out = engine("local", true)
        .render_source("page", "a@dump(missing.x)b", &data())
        .unwrap();
    assert_eq!(out, "ab");
}

#[cfg(feature = "dump")]
mod enabled {
    use super::*;

    fn dump(source: &str) -> String {
        engine("local", true)
            .render_source("page", source, &data())
            .unwrap()
    }

    #[test]
    fn shows_only_listed_fields_and_escapes_them() {
        let out = dump("@dump(user, ['id', 'name'])");
        assert_eq!(
            out,
            "<pre class=\"sword-dump\">{\n  id: 7,\n  name: &quot;&lt;Ada&gt;&quot;,\n  … 2 fields not listed\n}</pre>"
        );
        assert!(!out.contains("hunter2") && !out.contains("password"));
    }

    #[test]
    fn a_map_without_a_list_shows_no_field_names_or_values() {
        let out = dump("@dump(user)");
        assert_eq!(
            out,
            "<pre class=\"sword-dump\">{\n  … 4 fields not listed\n}</pre>"
        );
    }

    #[test]
    fn scalars_and_sequences_show_as_they_are() {
        assert_eq!(dump("@dump(n)"), "<pre class=\"sword-dump\">3</pre>");
        assert!(dump("@dump(user.roles)").contains("&quot;a&quot;,\n  &quot;b&quot;,"));
    }

    #[test]
    fn output_is_bounded() {
        let long = "x".repeat(500);
        let many: Vec<u32> = (0..500).collect();
        let out = engine("testing", true)
            .render_source("page", "@dump(s)@dump(l)", &json!({"s": long, "l": many}))
            .unwrap();
        assert!(out.contains(&format!("{}…", "x".repeat(200))), "{out}");
        assert!(!out.contains(&"x".repeat(201)));
        assert!(out.contains("… 450 more"));
        let deep = json!({"a": {"a": {"a": {"a": {"a": {"a": {"a": {"a": 1}}}}}}}});
        let out = engine("local", true)
            .render_source("page", "@dump(d, ['a'])", &json!({"d": deep}))
            .unwrap();
        assert!(out.contains("{… 1 fields}"), "{out}");
    }

    #[test]
    fn a_whole_render_is_capped() {
        let items: Vec<String> = (0..50).map(|_| "y".repeat(190)).collect();
        let out = engine("local", true)
            .render_source("page", "@dump(items)", &json!({"items": items}))
            .unwrap();
        assert!(out.len() < 9_000, "{}", out.len());
        assert!(out.contains("output truncated"));
    }

    #[test]
    fn the_value_is_evaluated_only_when_eligible_and_errors_are_located() {
        let error = engine("local", true)
            .render_source("page", "\n@dump(missing.x)", &data())
            .unwrap_err()
            .to_string();
        assert!(error.starts_with("page:2"), "{error}");
    }
}
