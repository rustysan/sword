//! Tests for sections.
use rust_avel_sword::Sword;
use serde_json::json;

fn render(source: &str) -> Result<String, rust_avel_sword::Error> {
    Sword::default().render_source("page", source, &json!({"v": "<v>"}))
}

#[test]
fn an_unresolved_parent_shows_nothing() {
    assert_eq!(
        render("@section('a')x[@parent]@endsection @yield('a')").unwrap(),
        " x[]"
    );
}

#[test]
fn yield_defaults_are_escaped_expressions_and_sections_win_over_them() {
    assert_eq!(
        render("@yield('t', v)|@yield('t', 'a<b')").unwrap(),
        "&lt;v&gt;|a&lt;b"
    );
    assert_eq!(
        render("@section('t', 'x')@yield('t', 'fallback')").unwrap(),
        "x"
    );
}

#[test]
fn inline_sections_escape_their_content() {
    assert_eq!(render("@section('t', v)@yield('t')").unwrap(), "&lt;v&gt;");
}

#[test]
fn append_and_overwrite_follow_definition_order() {
    // Later definitions play the layout's part: append goes after, overwrite replaces.
    assert_eq!(
        render("@section('a')1@endsection @section('a')2 @append @yield('a')").unwrap(),
        "  12 "
    );
    assert_eq!(
        render("@section('a')1@endsection @section('a')2 @overwrite @yield('a')").unwrap(),
        "  2 "
    );
}

#[test]
fn show_yields_the_section_where_it_ends() {
    assert_eq!(render("<i>@section('a')x @show</i>").unwrap(), "<i>x </i>");
}

#[test]
fn has_section_ignores_whitespace_only_sections() {
    let source = "@section('a')  @endsection@section('b')x@endsection\
        @hasSection('a')A@else a-missing @endif|@hasSection('b')B@endif|@sectionMissing('c')C@endif";
    assert_eq!(render(source).unwrap(), " a-missing |B|C");
}

#[test]
fn sections_do_not_leak_between_renders() {
    let engine = Sword::default();
    let data = json!({});
    assert_eq!(
        engine
            .render_source("one", "@section('s')one@endsection@yield('s')", &data)
            .unwrap(),
        "one"
    );
    assert_eq!(
        engine.render_source("two", "[@yield('s')]", &data).unwrap(),
        "[]"
    );
}

#[test]
fn view_data_cannot_forge_a_parent_marker() {
    // The marker carries a per-render token, so printed data is never spliced.
    let forged = "\u{e000}sword-parent:0:a\u{e001}";
    let output = Sword::default()
        .render_source(
            "page",
            "@section('a')[{{ v }}]@endsection@section('a')outer@endsection@yield('a')",
            &json!({"v": forged}),
        )
        .unwrap();
    assert_eq!(output, format!("[{forged}]"));
}

#[test]
fn malformed_section_directives_are_rejected_with_a_location() {
    for (source, expected) in [
        ("@parent", "@parent outside a section"),
        ("@show", "unexpected @show"),
        ("@append", "unexpected @append"),
        ("@stop", "unexpected @stop"),
        ("@overwrite", "unexpected @overwrite"),
        ("@section('a', 'b', 'c')", "expected @section"),
        ("@section(a)", "expected a quoted name"),
        ("@section('a b')", "invalid template or section name"),
        ("@yield('a', 'b', 'c')", "expected @yield"),
        ("@yield('a.b')", "invalid template or section name"),
        ("@hasSection(a)@endif", "expected a quoted name"),
        ("@section('a')x", "unclosed directive"),
        ("@hasSection('a')x", "unclosed directive"),
    ] {
        let error = render(source).unwrap_err().to_string();
        assert!(error.contains(expected), "{source}: {error}");
    }
}

#[test]
fn the_new_names_are_plain_text_without_directive_form() {
    assert_eq!(
        render("me@parent.dev @hasSection @sectionMissing").unwrap(),
        "me@parent.dev @hasSection @sectionMissing"
    );
}
