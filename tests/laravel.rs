//! Tests for laravel.
#![cfg(feature = "laravel")]
use laravel::{
    Application,
    config::Env,
    view::{data, view},
};
use rust_avel_sword::laravel::SwordServiceProvider;

mod common;

#[tokio::test]
async fn sword_and_jinja_resolve_together() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    let (sword, jinja) = app
        .scope(async || {
            (
                view("shared", data! { name => "<Ada>" })
                    .render()
                    .unwrap()
                    .into_string(),
                view("other", data! { name => "<Ada>" })
                    .render()
                    .unwrap()
                    .into_string(),
            )
        })
        .await;
    assert_eq!(sword.trim(), "Sword &lt;Ada&gt;");
    assert_eq!(jinja.trim(), "Jinja &lt;Ada&gt;");
}

#[tokio::test]
async fn csrf_uses_current_request_session() {
    use laravel::{http::Request, routing::Router, testing::MakesHttpRequests};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_config(|config, _| {
            config.app.key = Some(laravel::crypt::Encrypter::generate_key(
                laravel::crypt::Cipher::Aes256Cbc,
            ));
        })
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/form", |request: Request| async move {
                    Ok::<_, laravel::Error>(format!(
                        "{}{}",
                        request.session()?.token(),
                        view("form", ()).render()?
                    ))
                });
            });
        })
        .create();
    let response = app.get("/form").await;
    let body = response.assert_ok().text();
    let (token, html) = body.split_at(40);
    assert_eq!(
        html.trim(),
        format!(
            "<form><input type=\"hidden\" name=\"_token\" value=\"{token}\" autocomplete=\"off\"><input type=\"hidden\" name=\"_method\" value=\"PUT\"></form>"
        )
    );
}

#[tokio::test]
async fn validation_errors_use_laravel_view_data() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    let html = app
        .scope(async || {
            let errors = laravel::validation::InvalidInput::new()
                .with("email", "<invalid>")
                .with("email", "second");
            view("validation", ())
                .with_errors(errors)
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    assert_eq!(html.trim(), "<p>&lt;invalid&gt;</p>");
}

#[tokio::test]
async fn included_views_use_laravel_finder() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    let html = app
        .scope(async || {
            view("parent", data! { name => "<Ada>" })
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    assert_eq!(html.trim(), "<section>&lt;Ada&gt;\n</section>");
}

#[tokio::test]
async fn component_views_use_laravels_finder() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    let html = app
        .scope(async || {
            view("card-page", data! { name => "<Ada>" })
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    assert_eq!(
        html.trim(),
        "<article><h2>Welcome</h2><p>&lt;Ada&gt;</p></article>"
    );
}

#[tokio::test]
async fn framework_finder_only_loads_taken_includes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    app.scope(async || {
        assert_eq!(
            view("conditional", data! { show => false })
                .render()
                .unwrap()
                .as_str()
                .trim(),
            "safe"
        );
        assert!(
            view("conditional", data! { show => true })
                .render()
                .is_err()
        );
    })
    .await;
}

#[tokio::test]
async fn bound_expression_errors_and_null_values_cross_the_laravel_boundary() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    app.scope(async || {
        assert_eq!(
            view("expr", data! { value => serde_json::Value::Null })
                .render()
                .unwrap()
                .as_str()
                .trim(),
            "None| F"
        );
        assert!(view("expr", ()).render().is_err());
    })
    .await;
}

#[tokio::test]
async fn nested_template_error_reports_its_original_file_and_line() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    app.scope(async || {
        let error = view("source-parent", ()).render().unwrap_err();
        let template = error
            .downcast_ref::<laravel::view::TemplateError>()
            .expect("Laravel TemplateError");
        assert!(
            template
                .path()
                .ends_with("resources/views/source-child.sword.html"),
            "{}",
            template.path().display()
        );
        assert_eq!(template.line_number(), Some(2));
        assert!(
            template
                .to_string()
                .contains("source-parent.sword.html:2:1"),
            "{template}"
        );
    })
    .await;
}

#[tokio::test]
async fn flashed_named_form_errors_reach_normal_sword_views() {
    use laravel::{
        http::Redirect, routing::Router, testing::MakesHttpRequests, validation::InvalidInput,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = Application::configure()
        .replace_env(Env::from_iter([
            ("APP_BASE_PATH", root.to_str().unwrap()),
            ("SESSION_DRIVER", "memory"),
        ]))
        .with_config(|config, _| {
            config.app.key = Some(laravel::crypt::Encrypter::generate_key(
                laravel::crypt::Cipher::Aes256Cbc,
            ));
        })
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/forms", || async { view("named-bags", ()) });
                route.get("/flash-forms", || async {
                    Redirect::to("/forms")
                        .with_errors(InvalidInput::new().with("email", "<register>"))
                        .with_errors(
                            InvalidInput::new()
                                .with("email", "<login>")
                                .for_form("login"),
                        )
                });
            });
        })
        .create();
    let flashed = app.get("/flash-forms").await;
    let response = app.get("/forms").with_cookies_from(&flashed).await;
    assert_eq!(
        response.assert_ok().text().trim(),
        "<form><b>&lt;register&gt;</b></form><form><b>&lt;login&gt;</b></form>"
    );
}

#[tokio::test]
async fn normal_view_reuses_cache_and_reloads_nested_edits() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "sword-laravel-cache-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let views = root.join("resources/views");
    std::fs::create_dir_all(&views).unwrap();
    std::fs::write(views.join("page.sword.html"), "@include('child')").unwrap();
    std::fs::write(views.join("child.sword.html"), "Hello {{ name }}").unwrap();
    let provider = SwordServiceProvider::new();
    let registered = provider.clone();
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(registered);
        })
        .create();
    let before = provider.cache_stats();
    app.scope(async || {
        assert_eq!(
            view("page", data! {name => "Ada"})
                .render()
                .unwrap()
                .into_string(),
            "Hello Ada"
        );
        assert_eq!(
            view("page", data! {name => "Sam"})
                .render()
                .unwrap()
                .into_string(),
            "Hello Sam"
        );
        assert!(provider.cache_stats().compiled_root_hits > before.compiled_root_hits);
        std::fs::write(views.join("child.sword.html"), "changed {{ name }}").unwrap();
        assert_eq!(
            view("page", data! {name => "Ada"})
                .render()
                .unwrap()
                .into_string(),
            "changed Ada"
        );
        std::fs::write(
            views.join("child.sword.html"),
            "line
{{ missing }}",
        )
        .unwrap();
        let error = view("page", ()).render().unwrap_err();
        let error = error
            .downcast_ref::<laravel::view::TemplateError>()
            .unwrap();
        assert!(error.path().ends_with("child.sword.html"));
        assert_eq!(error.line_number(), Some(2));
    })
    .await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn adapter_renders_emit_a_span_without_request_data() {
    use std::sync::{Arc, Mutex};
    use tracing::field::{Field, Visit};
    use tracing_subscriber::{Layer, layer::SubscriberExt};

    struct Spans(Arc<Mutex<Vec<String>>>);
    struct Collect<'a>(&'a mut Vec<String>);
    impl Visit for Collect<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            self.0.push(format!("{}={value:?}", field.name()));
        }
    }
    impl<S: tracing::Subscriber> Layer<S> for Spans {
        fn on_new_span(
            &self,
            attrs: &tracing::span::Attributes<'_>,
            _: &tracing::span::Id,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut fields = Vec::new();
            attrs.record(&mut Collect(&mut fields));
            self.0.lock().unwrap().push(format!(
                "{} {}",
                attrs.metadata().name(),
                fields.join(" ")
            ));
        }
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut fields = Vec::new();
            event.record(&mut Collect(&mut fields));
            self.0
                .lock()
                .unwrap()
                .push(format!("event {}", fields.join(" ")));
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Spans(seen.clone()));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    // Process-wide: the Laravel application scope may render on another thread. This is the
    // only test in this binary that installs a subscriber.
    tracing::subscriber::set_global_default(subscriber).unwrap();
    app.scope(async || {
        let _html = view("shared", data! { name => "REQUEST-SECRET" })
            .render()
            .unwrap();
    })
    .await;
    let seen = seen.lock().unwrap().join("\n");
    assert!(seen.contains("sword.render"), "{seen}");
    assert!(seen.contains("source=\"laravel\""), "{seen}");
    assert!(seen.contains("view=\"shared\""), "{seen}");
    assert!(seen.contains("bytes="), "{seen}");
    assert!(!seen.contains("REQUEST-SECRET"), "{seen}");
}

fn fixture_app() -> Application {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create()
}

#[tokio::test]
async fn with_html_markup_is_not_escaped_and_other_values_still_are() {
    use laravel::view::Html;
    let rendered = fixture_app()
        .scope(async || {
            view("markup", data! { plain => "<i>", safe => "<u>" })
                .with_html("safe", Html::raw("<b>x</b>"))
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    assert_eq!(rendered.trim(), "<b>x</b>|&lt;i&gt;");
}

#[tokio::test]
async fn fragments_render_alone_and_missing_ones_are_template_errors() {
    let app = fixture_app();
    let (alone, whole, message) = app
        .scope(async || {
            let alone = view("fragment-page", data! { name => "<Ada>" })
                .fragment("card")
                .render()
                .unwrap()
                .into_string();
            let whole = view("fragment-page", data! { name => "<Ada>" })
                .fragment_if(false, "card")
                .render()
                .unwrap()
                .into_string();
            let message = view("fragment-page", data! { name => "<Ada>" })
                .fragment("absent")
                .render()
                .unwrap_err()
                .to_string();
            (alone, whole, message)
        })
        .await;
    assert_eq!(alone, "<b>&lt;Ada&gt;</b>");
    assert_eq!(whole, "<h1>Page</h1><b>&lt;Ada&gt;</b>");
    assert!(
        message.contains("fragment `absent` was not rendered"),
        "{message}"
    );
}

#[tokio::test]
async fn csrf_without_a_session_explains_how_to_get_one() {
    let message = fixture_app()
        .scope(async || view("form", ()).render().unwrap_err().to_string())
        .await;
    assert!(message.contains("@csrf needs a session token"), "{message}");
}

#[tokio::test]
async fn include_family_resolves_through_the_framework_finder() {
    let rendered = fixture_app()
        .scope(async || {
            view(
                "include-family",
                data! { name => "<Ada>", names => ["<x>", "y"] },
            )
            .render()
            .unwrap()
            .into_string()
        })
        .await;
    assert_eq!(rendered, "&lt;Ada&gt;\n|&lt;x&gt;\ny\n");
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Pill {
    text: String,
    #[serde(default)]
    count: u32,
}
impl rust_avel_sword::Component for Pill {}

fn typed_app(name: &str, typed: bool) -> (Application, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("sword-typed-app-{}-{name}", std::process::id()));
    let views = root.join("resources/views");
    std::fs::create_dir_all(views.join("components")).unwrap();
    std::fs::write(
        views.join("page.sword.html"),
        "<x-pill text=\"a\" count=\"2\" />",
    )
    .unwrap();
    std::fs::write(
        views.join("components/pill.sword.html"),
        "[{{ text }}:{{ count }}]",
    )
    .unwrap();
    let mut provider = SwordServiceProvider::new();
    if typed {
        provider = provider.component::<Pill>("pill").unwrap();
    }
    let app = common::app(&root)
        .with_providers(move |providers| {
            providers.add(provider);
        })
        .create();
    (app, root)
}

#[tokio::test]
async fn typed_components_and_caches_are_per_provider() {
    let (typed, typed_root) = typed_app("typed", true);
    let (plain, plain_root) = typed_app("plain", false);
    // The literal `count="2"` is a string: the typed engine refuses it, while the engine
    // without the registration still treats the tag as an anonymous component.
    let typed_error = typed
        .scope(async || view("page", data! {}).render().unwrap_err().to_string())
        .await;
    let plain_out = plain
        .scope(async || view("page", data! {}).render().unwrap().into_string())
        .await;
    assert!(
        typed_error.contains("invalid type: string"),
        "{typed_error}"
    );
    assert_eq!(plain_out, "[a:2]");
    std::fs::remove_dir_all(typed_root).ok();
    std::fs::remove_dir_all(plain_root).ok();
}

#[tokio::test]
async fn auth_context_crosses_the_view_boundary() {
    let root = std::env::temp_dir().join(format!("sword-auth-app-{}", std::process::id()));
    let views = root.join("resources/views");
    std::fs::create_dir_all(&views).unwrap();
    std::fs::write(
        views.join("page.sword.html"),
        "@auth hi @else bye @endauth|@can('edit', 3) edit @else no @endcan",
    )
    .unwrap();
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    let auth = rust_avel_sword::AuthContext::authenticated().ability_for("edit", 3, true);
    let missing = app
        .scope(async || view("page", data! {}).render().unwrap_err().to_string())
        .await;
    let rendered = app
        .scope(async || {
            view("page", data! { auth => auth })
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    std::fs::remove_dir_all(&root).ok();
    assert!(missing.contains("no auth context"), "{missing}");
    assert_eq!(rendered, " hi | edit ");
}

#[tokio::test]
async fn env_session_and_context_match_blade_through_the_adapter() {
    use laravel::{http::Request, routing::Router, testing::MakesHttpRequests};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app");
    let app = Application::configure()
        .replace_env(Env::from_iter([
            ("APP_BASE_PATH", root.to_str().unwrap()),
            ("APP_ENV", "staging"),
        ]))
        .with_config(|config, _| {
            config.app.key = Some(laravel::crypt::Encrypter::generate_key(
                laravel::crypt::Cipher::Aes256Cbc,
            ));
        })
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/host", |request: Request| async move {
                    let session = request.session()?;
                    session.put("status", "<ok>");
                    session.put("count", 0);
                    session.put("nothing", serde_json::Value::Null);
                    laravel::context::add("trace", "<t-1>");
                    Ok::<_, laravel::Error>(view("host", ()).render()?.into_string())
                });
                route.get("/nosession", |_: Request| async move {
                    Ok::<_, laravel::Error>(view("host", ()).render()?.into_string())
                });
            });
        })
        .create();
    let body = app.get("/host").await.assert_ok().text();
    let expected = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/blade/expected/host.html"),
    )
    .unwrap();
    assert_eq!(body, expected);
    // Without a stored session value or context value, the same view renders those blocks empty.
    let body = app.get("/nosession").await.assert_ok().text();
    assert!(
        !body.contains("&lt;ok&gt;") && !body.contains("&lt;t-1&gt;"),
        "{body}"
    );
}

fn vite_app(name: &str, hot: bool) -> (Application, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("sword-vite-{}-{name}", std::process::id()));
    let views = root.join("resources/views");
    std::fs::create_dir_all(&views).unwrap();
    std::fs::create_dir_all(root.join("public/build")).unwrap();
    std::fs::write(
        views.join("page.sword.html"),
        "@viteReactRefresh|@vite(['resources/js/app.js', 'resources/css/app.css'])|@vite(entry)",
    )
    .unwrap();
    std::fs::write(
        root.join("public/build/manifest.json"),
        r#"{
          "resources/js/app.js": {"file": "assets/app-abc.js", "isEntry": true, "src": "resources/js/app.js", "css": ["assets/app-def.css"]},
          "resources/css/app.css": {"file": "assets/site-123.css", "isEntry": true, "src": "resources/css/app.css"}
        }"#,
    )
    .unwrap();
    if hot {
        std::fs::write(root.join("public/hot"), "http://localhost:5173").unwrap();
    }
    let app = common::app(&root)
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .create();
    (app, root)
}

#[tokio::test]
async fn vite_renders_trusted_asset_tags_from_the_manifest_and_the_dev_server() {
    let (built, built_root) = vite_app("built", false);
    let html = built
        .scope(async || {
            view("page", data! { entry => "resources/js/app.js" })
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    std::fs::remove_dir_all(built_root).ok();
    assert!(html.contains("<link rel=\"stylesheet\" href=\""), "{html}");
    assert!(
        html.contains("assets/app-abc.js") && html.contains("assets/site-123.css"),
        "{html}"
    );
    assert!(html.contains("<script type=\"module\""), "{html}");

    let (hot, hot_root) = vite_app("hot", true);
    let html = hot
        .scope(async || {
            view("page", data! { entry => "resources/js/app.js" })
                .render()
                .unwrap()
                .into_string()
        })
        .await;
    std::fs::remove_dir_all(hot_root).ok();
    assert!(
        html.contains("http://localhost:5173/@vite/client"),
        "{html}"
    );
    assert!(
        html.contains("http://localhost:5173/resources/js/app.js"),
        "{html}"
    );
}

#[cfg(feature = "dump")]
mod dump {
    use super::common::{self, Scratch};
    use laravel::view::{data, view};
    use rust_avel_sword::laravel::SwordServiceProvider;

    const PAGE: &str = "[@dump(user, ['name'])][@dump(missing.x)]";

    async fn render(app: &laravel::Application) -> Result<String, String> {
        app.scope(async || {
            view(
                "page",
                data! { user => serde_json::json!({"name": "Ada", "password": "x"}) },
            )
            .render()
            .map(|html| html.into_string())
            .map_err(|error| error.to_string())
        })
        .await
    }

    #[tokio::test]
    async fn dump_runs_when_enabled_in_a_development_environment() {
        let scratch = Scratch::new("dump-local", &[("page.sword.html", PAGE)]);
        let app = common::app(&scratch.0)
            .with_env("APP_ENV", "local")
            .with_providers(|providers| {
                providers.add(SwordServiceProvider::new().dump(true));
            })
            .create();
        // The second dump's argument is evaluated in development, and fails.
        let error = render(&app).await.unwrap_err();
        assert!(error.contains("undefined value"), "{error}");
    }

    #[tokio::test]
    async fn dump_is_inert_when_not_enabled() {
        let scratch = Scratch::new("dump-off", &[("page.sword.html", PAGE)]);
        for environment in ["local", "production"] {
            let app = common::app(&scratch.0)
                .with_env("APP_ENV", environment)
                .with_providers(|providers| {
                    providers.add(SwordServiceProvider::new());
                })
                .create();
            assert_eq!(render(&app).await.unwrap(), "[][]", "{environment}");
        }
    }

    #[tokio::test]
    async fn enabling_dump_outside_development_stops_the_application_booting() {
        let scratch = Scratch::new("dump-prod", &[("page.sword.html", PAGE)]);
        for environment in ["production", "staging"] {
            let error = common::app(&scratch.0)
                .with_env("APP_ENV", environment)
                .with_providers(|providers| {
                    providers.add(SwordServiceProvider::new().dump(true));
                })
                .create()
                .boot()
                .await
                .expect_err("booting should fail");
            let message = error.to_string();
            assert!(
                message.contains("@dump is enabled") && message.contains(environment),
                "{message}"
            );
        }
    }

    #[tokio::test]
    async fn the_environment_setting_enables_dump_and_the_builder_overrides_it() {
        let scratch = Scratch::new("dump-env", &[("page.sword.html", PAGE)]);
        // `SWORD_DUMP=true` enables it in development...
        let app = common::app(&scratch.0)
            .with_env("APP_ENV", "local")
            .with_env("SWORD_DUMP", "true")
            .with_providers(|providers| {
                providers.add(SwordServiceProvider::new());
            })
            .create();
        assert!(render(&app).await.unwrap_err().contains("undefined value"));
        // ...stops a production boot...
        let error = common::app(&scratch.0)
            .with_env("APP_ENV", "production")
            .with_env("SWORD_DUMP", "true")
            .with_providers(|providers| {
                providers.add(SwordServiceProvider::new());
            })
            .create()
            .boot()
            .await;
        assert!(error.is_err());
        // ...and an explicit `.dump(false)` wins over the environment.
        let app = common::app(&scratch.0)
            .with_env("APP_ENV", "production")
            .with_env("SWORD_DUMP", "true")
            .with_providers(|providers| {
                providers.add(SwordServiceProvider::new().dump(false));
            })
            .create();
        app.boot().await.unwrap();
        assert_eq!(render(&app).await.unwrap(), "[][]");
    }
}

mod settings {
    use super::common::{self, Scratch};
    use rust_avel_sword::laravel::{SwordServiceProvider, SwordSettings};

    fn page() -> Scratch {
        Scratch::new("settings", &[("page.sword.html", "x")])
    }

    #[tokio::test]
    async fn defaults_come_from_the_registered_section() {
        let scratch = page();
        let provider = SwordServiceProvider::new();
        let app = common::app(&scratch.0)
            .with_providers({
                let provider = provider.clone();
                move |providers| {
                    providers.add(provider);
                }
            })
            .create();
        let settings = app.config().section::<SwordSettings>();
        assert_eq!(settings.cache_capacity, 128);
        assert!(!settings.dump);
        assert_eq!(provider.cache_stats().capacity, 128);
    }

    #[tokio::test]
    async fn the_environment_sets_the_cache_capacity() {
        let scratch = page();
        let provider = SwordServiceProvider::new();
        let app = common::app(&scratch.0)
            .with_env("SWORD_CACHE_CAPACITY", "7")
            .with_providers({
                let provider = provider.clone();
                move |providers| {
                    providers.add(provider);
                }
            })
            .create();
        assert_eq!(app.config().section::<SwordSettings>().cache_capacity, 7);
        assert_eq!(provider.cache_stats().capacity, 7);
    }

    #[tokio::test]
    async fn application_config_overrides_the_environment_and_the_builder_overrides_both() {
        let scratch = page();
        let provider = SwordServiceProvider::new();
        let _app = common::app(&scratch.0)
            .with_env("SWORD_CACHE_CAPACITY", "7")
            .with_config(|config, _| {
                config.section_mut::<SwordSettings>().cache_capacity = 9;
            })
            .with_providers({
                let provider = provider.clone();
                move |providers| {
                    providers.add(provider);
                }
            })
            .create();
        assert_eq!(provider.cache_stats().capacity, 9);

        let explicit = SwordServiceProvider::new().with_cache_capacity(3);
        let _app = common::app(&scratch.0)
            .with_env("SWORD_CACHE_CAPACITY", "7")
            .with_providers({
                let explicit = explicit.clone();
                move |providers| {
                    providers.add(explicit);
                }
            })
            .create();
        assert_eq!(explicit.cache_stats().capacity, 3);
    }

    #[tokio::test]
    async fn malformed_environment_values_stop_startup() {
        let scratch = page();
        let result = std::panic::catch_unwind(|| {
            common::app(&scratch.0)
                .with_env("SWORD_CACHE_CAPACITY", "lots")
                .with_providers(|providers| {
                    providers.add(SwordServiceProvider::new());
                })
                .create()
        });
        let Err(panic) = result else {
            panic!("startup should fail");
        };
        let message = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default();
        assert!(message.contains("SWORD_CACHE_CAPACITY"), "{message}");
    }
}

async fn who(
    laravel::routing::Params(id): laravel::routing::Params<u32>,
    request: laravel::http::Request,
) -> laravel::Result<String> {
    let who = format!("user-{id}");
    request.session()?.put("who", &who);
    laravel::context::add("who", &who);
    // Yield so the requests interleave between recording and rendering.
    tokio::task::yield_now().await;
    let auth = rust_avel_sword::AuthContext::authenticated().ability_for("see", id, id % 2 == 0);
    Ok(view("who", data! { id => id, auth => auth })
        .render()?
        .into_string())
}

/// Request-derived data (session values, the context, the auth decisions the handler made)
/// must never leak between requests that are in flight at the same time.
#[tokio::test]
async fn concurrent_requests_keep_their_session_context_and_auth_apart() {
    use laravel::{routing::Router, testing::MakesHttpRequests};
    let root = std::env::temp_dir().join(format!("sword-isolation-{}", std::process::id()));
    let views = root.join("resources/views");
    std::fs::create_dir_all(&views).unwrap();
    std::fs::write(
        views.join("who.sword.html"),
        "{{ id }}:@session('who'){{ value }}@endsession:@context('who'){{ value }}@endcontext:@can('see', id)yes@else no@endcan",
    )
    .unwrap();
    let app = common::app(&root)
        .with_config(|config, _| {
            config.app.key = Some(laravel::crypt::Encrypter::generate_key(
                laravel::crypt::Cipher::Aes256Cbc,
            ));
        })
        .with_providers(|providers| {
            providers.add(SwordServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/who/{id}", who);
            });
        })
        .create();
    let requests = (1..=12u32).map(|id| {
        let app = &app;
        async move { (id, app.get(format!("/who/{id}")).await.assert_ok().text()) }
    });
    let responses = futures_join(requests).await;
    std::fs::remove_dir_all(&root).ok();
    assert_eq!(responses.len(), 12);
    for (id, body) in responses {
        let allowed = if id % 2 == 0 { "yes" } else { " no" };
        assert_eq!(body, format!("{id}:user-{id}:user-{id}:{allowed}"));
    }
}

/// Polls every future on the current task, so they interleave at each await point.
async fn futures_join<F: std::future::Future>(
    futures: impl IntoIterator<Item = F>,
) -> Vec<F::Output> {
    use std::{pin::Pin, task::Poll};
    let mut pending: Vec<Option<Pin<Box<F>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut done: Vec<Option<F::Output>> = pending.iter().map(|_| None).collect();
    std::future::poll_fn(move |cx| {
        let mut remaining = false;
        for (slot, output) in pending.iter_mut().zip(done.iter_mut()) {
            if let Some(future) = slot {
                match future.as_mut().poll(cx) {
                    Poll::Ready(value) => {
                        *output = Some(value);
                        *slot = None;
                    }
                    Poll::Pending => remaining = true,
                }
            }
        }
        if remaining {
            Poll::Pending
        } else {
            Poll::Ready(done.iter_mut().map(|o| o.take().unwrap()).collect())
        }
    })
    .await
}
