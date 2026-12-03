//! Tests for host values.
use rust_avel_sword::{Config, ConfigBuilder, ConfigError, Error, Sword};
use serde_json::json;

fn sword(environment: &str) -> Sword {
    Sword::new(Config::builder().environment(environment).build().unwrap())
}

fn render(environment: &str, source: &str) -> Result<String, Error> {
    sword(environment).render_source("page", source, &json!({}))
}

#[test]
fn env_matches_names_lists_and_wildcards() {
    assert_eq!(render("local", "@env('local') a @endenv").unwrap(), " a ");
    assert_eq!(render("staging", "@env('local') a @endenv").unwrap(), "");
    assert_eq!(
        render("staging", "@env('local', 'staging') a @endenv").unwrap(),
        " a "
    );
    assert_eq!(
        render("staging", "@env(['prod', 'staging']) a @endenv").unwrap(),
        " a "
    );
    assert_eq!(
        render("review-42", "@env('review-*') a @endenv").unwrap(),
        " a "
    );
    assert_eq!(render("a-b-c", "@env('a-*-c') a @endenv").unwrap(), " a ");
    assert_eq!(render("ab", "@env('a*b*') a @endenv").unwrap(), " a ");
    assert_eq!(render("ac", "@env('a*b') a @endenv").unwrap(), "");
}

#[test]
fn production_and_else_branches() {
    assert_eq!(
        render("production", "@production p @else d @endproduction").unwrap(),
        " p "
    );
    assert_eq!(
        render("local", "@production p @else d @endproduction").unwrap(),
        " d "
    );
    assert_eq!(
        render("local", "@env('prod') a @elseif(true) b @else c @endenv").unwrap(),
        " b "
    );
}

#[test]
fn the_default_environment_is_production() {
    let out = Sword::default()
        .render_source(
            "page",
            "@production p @endproduction@env('local') l @endenv",
            &json!({}),
        )
        .unwrap();
    assert_eq!(out, " p ");
}

#[test]
fn environment_configuration_is_validated_and_read_from_the_environment() {
    assert!(matches!(
        Config::builder().environment("").build(),
        Err(ConfigError::InvalidEnvironment)
    ));
    assert!(matches!(
        Config::builder().environment("a b").build(),
        Err(ConfigError::InvalidEnvironment)
    ));
    assert!(
        Config::builder()
            .environment("x".repeat(65))
            .build()
            .is_err()
    );
    let config =
        ConfigBuilder::from_vars(|name| (name == "SWORD_ENVIRONMENT").then(|| "staging".into()))
            .unwrap()
            .build()
            .unwrap();
    assert_eq!(config.environment(), "staging");
    let overridden =
        ConfigBuilder::from_vars(|name| (name == "SWORD_ENVIRONMENT").then(|| "staging".into()))
            .unwrap()
            .environment("local")
            .build()
            .unwrap();
    assert_eq!(overridden.environment(), "local");
}

#[test]
fn syntax_errors() {
    for source in [
        "@env() x @endenv",
        "@endenv",
        "@env('a') x @endproduction",
        "@production x @endenv",
        "@session('a') x @else y @endsession",
        "@session() x @endsession",
        "@endsession",
        "@session('a') x @endcontext",
    ] {
        assert!(
            matches!(render("local", source), Err(Error::Syntax { .. })),
            "{source}"
        );
    }
}

#[test]
fn session_and_context_need_the_adapter() {
    for source in ["@session('a') x @endsession", "@context('a') x @endcontext"] {
        let error = render("local", source).unwrap_err().to_string();
        assert!(
            error.contains("needs the Laravel adapter"),
            "{source}: {error}"
        );
    }
}

#[test]
fn text_stays_text() {
    assert_eq!(
        render("local", "me@env.com me@production.net @session @context").unwrap(),
        "me@env.com me@production.net @session @context"
    );
}

#[test]
fn vite_needs_the_adapter_and_checks_its_arguments() {
    for source in ["@vite('a.js')", "@viteReactRefresh"] {
        let error = render("local", source).unwrap_err().to_string();
        assert!(
            error.contains("needs the Laravel adapter"),
            "{source}: {error}"
        );
    }
    for source in ["@vite('a.js', 'build')", "@vite()", "@vite(['a'], 'dir')"] {
        assert!(
            matches!(render("local", source), Err(Error::Syntax { .. })),
            "{source}"
        );
    }
    assert_eq!(
        render("local", "me@viteReactRefresh.dev").unwrap(),
        "me@viteReactRefresh.dev"
    );
}
