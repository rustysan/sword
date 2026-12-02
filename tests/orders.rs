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
    let engine = Sword::new(Config {
        roots: vec![
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views"),
        ],
    });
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
