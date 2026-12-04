//! Tests for orders.
use rust_avel_sword::Sword;
use serde_json::json;

#[test]
fn orders_render_and_escape() {
    let source = "{{-- hidden --}}@forelse(orders as order)<p>{{ order.reference }}</p>@empty<p>Empty</p>@endforelse";
    let engine = Sword::default();
    assert_eq!(
        engine
            .render_source(
                "orders",
                source,
                &json!({"orders":[{"reference":"<script>"}]})
            )
            .unwrap(),
        "<p>&lt;script&gt;</p>"
    );
    assert_eq!(
        engine
            .render_source("orders", source, &json!({"orders":[]}))
            .unwrap(),
        "<p>Empty</p>"
    );
}
#[test]
fn nested_and_errors() {
    let engine = Sword::default();
    assert_eq!(
        engine
            .render_source(
                "test",
                "@if(name == 'a)')@foreach(items as item){{ item }}@endforeach@else no@endif",
                &json!({"name":"a)","items":[1,2]})
            )
            .unwrap(),
        "12"
    );
    assert!(
        engine
            .render_source("test", "\n@if(foo)", &json!({}))
            .unwrap_err()
            .to_string()
            .contains("test:2:")
    );
}

#[test]
fn includes_and_layouts_share_render_scope() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let output = engine
        .render("orders.index", &json!({"orders": ["<one>", "two"]}))
        .unwrap();
    assert_eq!(
        output.trim(),
        "<main><ul><li>&lt;one&gt;</li>\n<li>two</li>\n</ul></main>"
    );
}

#[test]
fn invalid_view_names_are_rejected() {
    assert!(Sword::default().render("../secret", &json!({})).is_err());
}

#[test]
fn interpolation_ignores_directives_and_braces_inside_quotes() {
    let engine = Sword::default();
    assert_eq!(
        engine
            .render_source("quoted", "{{ '@if(x) }}' }}", &json!({}))
            .unwrap(),
        "@if(x) }}"
    );
    assert!(
        engine
            .render_source("quoted", "{{ 'unfinished'", &json!({}))
            .is_err()
    );
}

#[test]
fn form_fields_escape_values() {
    let output = Sword::default()
        .render_source(
            "form",
            "@csrf@method(method)",
            &json!({"__sword_csrf": "a\"<", "method": "PUT\"<"}),
        )
        .unwrap();
    assert_eq!(
        output,
        "<input type=\"hidden\" name=\"_token\" value=\"a&quot;&lt;\" autocomplete=\"off\"><input type=\"hidden\" name=\"_method\" value=\"PUT&quot;&lt;\">"
    );
}

#[test]
fn backend_calls_and_control_tags_are_rejected() {
    let sword = Sword::default();
    for source in [
        "{{ name|safe }}",
        "{{ helper(name) }}",
        "{% autoescape false %}{{ name }}{% endautoescape %}",
        "@if(helper())yes@endif",
    ] {
        assert!(
            sword
                .render_source("unsafe", source, &json!({"name": "<x>"}))
                .is_err(),
            "{source}"
        );
    }
    assert_eq!(
        sword
            .render_source(
                "expr",
                "@if(user.age >= 18 and not user.blocked){{ user.name }}@endif",
                &json!({"user":{"age":18,"blocked":false,"name":"Ada"}})
            )
            .unwrap(),
        "Ada"
    );
}

#[test]
fn validation_message_is_scoped_and_escaped() {
    let sword = Sword::default();
    let template = "@error('email')<p>{{ message }}</p>@enderror";
    assert_eq!(
        sword.render_source("form", template, &json!({})).unwrap(),
        ""
    );
    assert_eq!(
        sword
            .render_source("form", template, &json!({"errors":{"email":["<invalid>"]}}))
            .unwrap(),
        "<p>&lt;invalid&gt;</p>"
    );
}

#[test]
fn cyclic_dependencies_return_a_cycle_error() {
    use rust_avel_sword::{Config, Error};
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let error = engine.render("cycles.a", &json!({})).unwrap_err();
    assert!(matches!(error, Error::Cycle(ref path) if path == "cycles.a -> cycles.b -> cycles.a"));
}

#[test]
fn self_closing_components_bind_and_escape_props() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let html = engine.render_source("orders", "@foreach(orders as order)<x-order-row title=\"Recent & new\" :order=\"order\" />@endforeach", &json!({"orders":[{"reference":"<script>"}]})).unwrap();
    assert_eq!(html, "<li title=\"Recent &amp; new\">&lt;script&gt;</li>\n");
}

#[test]
fn paired_components_render_default_and_named_slots_as_markup() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let source = "<x-layout title=\"Orders\"><b>Before {{ user }}</b><x-slot name=\"header\"><em>{{ user }}</em></x-slot><p>After</p></x-layout>";
    let html = engine
        .render_source("orders", source, &json!({"user":"<Ada>"}))
        .unwrap();
    assert_eq!(
        html.trim(),
        "<h1>Orders</h1><header><em>&lt;Ada&gt;</em></header><main><b>Before &lt;Ada&gt;</b><p>After</p></main>"
    );
}

#[test]
fn nested_components_inside_named_slots_keep_markup_and_escape_values() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let source = "<x-layout title=\"Orders\"><x-slot name=\"header\"><x-order-row title=\"T\" :order=\"order\" /></x-slot>Body</x-layout>";
    let html = engine
        .render_source("nested", source, &json!({"order":{"reference":"<x>"}}))
        .unwrap();
    assert_eq!(
        html.trim(),
        "<h1>Orders</h1><header><li title=\"T\">&lt;x&gt;</li>\n</header><main>Body</main>"
    );
    assert!(
        engine
            .render_source("bad", "<x-layout></x-other>", &json!({}))
            .is_err()
    );
}

#[test]
fn component_declared_defaults_apply_only_when_prop_is_absent() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let template = "<x-notice>One</x-notice><x-notice type=\"warning\">Two</x-notice>";
    let html = engine
        .render_source("page", template, &json!({"type":"caller"}))
        .unwrap();
    assert_eq!(
        html,
        "<div class=\"info\">One</div>\n<div class=\"warning\">Two</div>\n"
    );
}

#[test]
fn component_attributes_merge_and_escape() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let html = engine
        .render_source(
            "button",
            "<x-button type=\"submit\" class=\"primary\" :id=\"id\">OK</x-button>",
            &json!({"id":"x\"<"}),
        )
        .unwrap();
    assert_eq!(
        html.trim(),
        "<button type=\"submit\" class=\"base primary\" id=\"x&quot;&lt;\">OK</button>"
    );
}

#[test]
fn component_colon_attributes_forward_without_changing_later_props() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views");
    let engine = Sword::new(
        rust_avel_sword::Config::builder()
            .root(root)
            .build()
            .unwrap(),
    );
    let html = engine
        .render_source(
            "button",
            r#"<x-button :rusty:click="action" type="submit" data-id="one">OK</x-button>"#,
            &json!({"action": "Save\"<"}),
        )
        .unwrap();
    assert!(html.contains("rusty:click=\"Save&quot;&lt;\""), "{html}");
    assert!(html.contains("type=\"submit\""), "{html}");
    assert!(html.contains("data-id=\"one\""), "{html}");
}

#[test]
fn invalid_attribute_names_are_not_rendered_as_trusted_markup() {
    // Reserved component state cannot be supplied as data, so an injected attribute
    // map never reaches trusted attribute rendering.
    let result = Sword::default()
        .render_source(
            "unsafe",
            "{{ attributes }}",
            &json!({"__sword_attrs":{"onload=\"x\"":"value"},"__sword_declared":[]}),
        )
        .unwrap();
    assert!(!result.contains("onload"), "{result}");
}

#[test]
fn backend_errors_keep_source_lines_after_multiline_directives() {
    use rust_avel_sword::Error;
    let source = "@foreach(\n  items as item\n)\n{{ item.missing }}\n@endforeach";
    let error = Sword::default()
        .render_source("orders", source, &json!({"items":[{}]}))
        .unwrap_err();
    assert!(matches!(error, Error::Render { line: 4, .. }), "{error}");
}

#[test]
fn errors_in_includes_identify_the_dependency_and_original_line() {
    use rust_avel_sword::{Config, Error};
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let error = engine
        .render_source("parent", "@include('orders.broken')", &json!({}))
        .unwrap_err();
    assert!(
        matches!(error, Error::Syntax { ref template, line: 2, column: 1, .. } if template == "orders.broken")
    );
}

#[test]
fn cycles_are_checked_only_when_dependencies_are_visited() {
    use rust_avel_sword::{Config, Error};
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    assert_eq!(
        engine
            .render("visit.conditional", &json!({"show":false}))
            .unwrap(),
        " safe\n"
    );
    for (view, data) in [
        ("visit.conditional", json!({"show":true})),
        ("visit.include-cycle", json!({})),
        ("visit.extends-a", json!({})),
    ] {
        let error = engine.render(view, &data).unwrap_err();
        assert!(matches!(error, Error::Cycle(_)), "{view}: {error}");
    }
    let missing = engine
        .render_source(
            "missing",
            "@if(show)@include('missing.view')@endif",
            &json!({"show":true}),
        )
        .unwrap_err();
    assert!(matches!(missing, Error::NotFound(ref name) if name == "missing.view"));
}

#[test]
fn visited_dependencies_are_limited_to_64() {
    use rust_avel_sword::{Config, Error};
    let root = std::env::temp_dir().join(format!("sword-depth-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..65 {
        std::fs::write(
            root.join(format!("v{i}.sword.html")),
            if i < 64 {
                format!("@include('v{}')", i + 1)
            } else {
                "end".to_owned()
            },
        )
        .unwrap();
    }
    let engine = Sword::new(Config::builder().roots(vec![root.clone()]).build().unwrap());
    assert_eq!(engine.render("v1", &json!({})).unwrap(), "end");
    let error = engine.render("v0", &json!({})).unwrap_err();
    std::fs::remove_dir_all(root).unwrap();
    assert!(matches!(error, Error::DependencyDepth(_)), "{error}");
}

#[test]
fn repeated_includes_release_the_active_dependency() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let source = "@include('orders.row')@include('orders.row')";
    assert_eq!(
        engine
            .render_source("parent", source, &json!({"order":"<x>"}))
            .unwrap(),
        "<li>&lt;x&gt;</li>\n<li>&lt;x&gt;</li>\n"
    );
}

#[test]
fn reserved_data_keys_do_not_shadow_template_helpers() {
    let data = json!({
        "__sword_stack": "x",
        "__sword_yield": 1,
        "__sword_push": "x",
        "__sword_section": "x",
        "__sword_once": "x",
        "__sword_loop": {"index": 7},
        "items": ["a"]
    });
    let source = "@once@push('s')P@endpush@endonce@section('t')T@endsection@stack('s')@yield('t')@foreach(items as item){{ loop.index }}@endforeach";
    assert_eq!(
        Sword::default()
            .render_source("reserved", source, &data)
            .unwrap(),
        "PT0"
    );
}

#[test]
fn component_tags_require_a_letter_after_the_prefix() {
    let source = "<script>if (a<x-1 && b</x-2) {}</script>";
    assert_eq!(
        Sword::default()
            .render_source("script", source, &json!({}))
            .unwrap(),
        source
    );
}

#[test]
fn components_whose_names_start_with_slot_are_not_slots() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    assert_eq!(
        engine
            .render_source("page", "<x-slotted label=\"Hi\" />", &json!({}))
            .unwrap(),
        "<em>Hi</em>"
    );
}

#[test]
fn attribute_merge_defaults_may_contain_commas() {
    use rust_avel_sword::Config;
    let engine = Sword::new(
        Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
            ])
            .build()
            .unwrap(),
    );
    let data = json!({"items": ["p, q"], "n": 1});
    let html = engine
        .render_source("page", "<x-commas class=\"c\">T</x-commas>", &data)
        .unwrap();
    assert_eq!(
        html.trim(),
        "<p class=\"a, b c\" title=\"x, &quot;y&quot;, z\" data-list=\"p, q\" data-n=\"2\">T</p>"
    );
}

#[test]
fn malformed_attribute_merge_lists_are_syntax_errors() {
    use rust_avel_sword::{Config, Error};
    let engine = Sword::new(Config::default());
    for source in [
        "{{ attributes.merge(['class' => 'a', 'b']) }}",
        "{{ attributes.merge([class => 'a']) }}",
        "{{ attributes.merge(['bad name' => 'a']) }}",
        "{{ attributes.merge(['class' => f(x)]) }}",
        "{{ attributes.merge('class') }}",
    ] {
        assert!(
            matches!(
                engine.render_source("bad", source, &json!({})),
                Err(Error::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn csrf_without_a_token_explains_how_to_get_one() {
    use rust_avel_sword::Error;
    let error = Sword::default()
        .render_source("form", "<form>\n@csrf\n</form>", &json!({}))
        .unwrap_err();
    assert!(matches!(error, Error::Render { line: 2, .. }), "{error}");
    let message = error.to_string();
    assert!(message.contains("@csrf needs a session token"), "{message}");
    assert!(message.contains("__sword_csrf"), "{message}");
}
