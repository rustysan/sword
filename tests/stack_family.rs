//! Tests for stack family.
use rust_avel_sword::{Error, Sword};
use serde_json::json;

fn render(source: &str) -> Result<String, Error> {
    Sword::default().render_source("page", source, &json!({}))
}

#[test]
fn prepend_prints_newest_first_before_pushed_content() {
    assert_eq!(
        render("@push('s')a @endpush @prepend('s')b @endprepend @prepend('s')c @endprepend @push('s')d @endpush[@stack('s')]")
            .unwrap(),
        "   [c b a d ]"
    );
}

#[test]
fn keyed_once_blocks_share_one_key_for_the_whole_render() {
    assert_eq!(
        render("@once('k')A@endonce@once('k')B@endonce@once('j')C@endonce").unwrap(),
        "AC"
    );
}

#[test]
fn once_keys_do_not_leak_between_renders() {
    let engine = Sword::default();
    for _ in 0..2 {
        assert_eq!(
            engine
                .render_source("p", "@once('k')A@endonce", &json!({}))
                .unwrap(),
            "A"
        );
    }
}

#[test]
fn a_skipped_push_once_never_evaluates_its_content() {
    // `missing` would be a strict-undefined error if the second block ran.
    assert_eq!(
        render("@pushOnce('s', 'k')1@endPushOnce@pushOnce('s', 'k'){{ missing }}@endPushOnce[@stack('s')]")
            .unwrap(),
        "[1]"
    );
}

#[test]
fn keyless_once_blocks_run_once_per_call_site() {
    let output = Sword::default()
        .render_source(
            "page",
            "@foreach(items as item)@pushOnce('s')P@endPushOnce@prependOnce('s')Q@endPrependOnce@endforeach[@stack('s')]",
            &json!({"items": [1, 2, 3]}),
        )
        .unwrap();
    assert_eq!(output, "[QP]");
}

#[test]
fn stack_defaults_are_raw_literals_and_only_used_when_nothing_was_pushed() {
    assert_eq!(render("@stack('s', '<i>none</i>')").unwrap(), "<i>none</i>");
    assert_eq!(render("@push('s')@endpush@stack('s', 'none')").unwrap(), "");
    assert_eq!(
        render("@prepend('s')x@endprepend@stack('s', 'none')").unwrap(),
        "x"
    );
}

#[test]
fn malformed_stack_directives_are_rejected() {
    for (source, expected) in [
        ("@push('a', 'b')", "expected @push"),
        ("@push(a)", "expected a quoted stack name"),
        ("@push('a b')", "invalid stack name"),
        ("@prepend('a')x@endpush", "unexpected @endpush"),
        ("@push('a')x@endprepend", "unexpected @endprepend"),
        ("@pushOnce('a')x@endprepend", "unexpected @endprepend"),
        ("@pushOnce('a')x@endonce", "unexpected @endonce"),
        ("@prependOnce('a')x@endPushOnce", "unexpected @endPushOnce"),
        (
            "@pushOnce('a', 'k', 'j')x@endPushOnce",
            "expected @pushOnce",
        ),
        (
            "@pushOnce('a', k)x@endPushOnce",
            "expected a quoted once key",
        ),
        ("@pushOnce('a', 'k k')x@endPushOnce", "invalid once key"),
        ("@once('a', 'b')x@endonce", "expected @once"),
        ("@once(k)x@endonce", "expected a quoted once key"),
        ("@stack('a', b)", "quoted literal"),
        ("@stack('a', 'b', 'c')", "expected @stack"),
        ("@endPushOnce", "unexpected @endPushOnce"),
        ("@pushOnce('a')x", "unclosed directive"),
    ] {
        let error = render(source).unwrap_err().to_string();
        assert!(error.contains(expected), "{source}: {error}");
    }
}

#[test]
fn the_new_names_are_plain_text_without_an_argument_list() {
    assert_eq!(
        render("me@prepend.dev @pushOnce @prependOnce").unwrap(),
        "me@prepend.dev @pushOnce @prependOnce"
    );
}

#[test]
fn concurrent_renders_keep_once_keys_and_prepends_separate() {
    let engine = std::sync::Arc::new(Sword::default());
    let threads: Vec<_> = (0..12)
        .map(|i| {
            let engine = std::sync::Arc::clone(&engine);
            std::thread::spawn(move || {
                let data = json!({"n": i});
                let output = engine
                    .render_source(
                        "page",
                        "@pushOnce('s', 'k'){{ n }}@endPushOnce@pushOnce('s', 'k')again@endPushOnce@prepend('s')<@endprepend[@stack('s')]",
                        &data,
                    )
                    .unwrap();
                assert_eq!(output, format!("[<{i}]"));
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}
