//! Malformed input must produce an error or output, never a panic or a hang.
use rust_avel_sword::{AuthContext, Config, Error, Sword};
use serde_json::json;
use std::path::{Path, PathBuf};

fn fixtures(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            fixtures(&path, found);
        } else if path.to_str().is_some_and(|p| {
            p.ends_with(".sword.html") || p.ends_with(".html") && p.contains("/views/")
        }) {
            found.push(path);
        }
    }
}

/// A small deterministic generator, so a failure can be reproduced.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        usize::try_from(self.0 >> 33).unwrap() % bound.max(1)
    }
}

fn boundary(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn data() -> serde_json::Value {
    json!({
        "name": "<Ada>", "items": [1, 2, 3], "rows": [{"id": 1}], "user": {"id": 1},
        "auth": AuthContext::authenticated().ability("a", true),
    })
}

fn sources() -> Vec<String> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut paths = Vec::new();
    fixtures(&base, &mut paths);
    assert!(paths.len() > 20, "found only {} fixtures", paths.len());
    paths
        .iter()
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect()
}

fn render(sword: &Sword, source: &str) -> Result<String, Error> {
    sword.render_source("fuzz", source, &data())
}

#[test]
fn every_prefix_of_every_fixture_renders_or_errors() {
    let sword = Sword::default();
    let mut count = 0;
    for source in sources() {
        let step = (source.len() / 40).max(1);
        let mut at = 0;
        while at <= source.len() {
            let cut = boundary(&source, at);
            let _ = render(&sword, &source[..cut]);
            let _ = render(&sword, &source[cut..]);
            count += 2;
            at += step;
        }
    }
    assert!(count > 500, "{count}");
}

#[test]
fn random_deletions_duplications_and_swaps_never_panic() {
    let sword = Sword::default();
    let mut random = Lcg(0x5eed);
    let mut cases = 0;
    for source in sources() {
        for _ in 0..40 {
            let a = boundary(&source, random.next(source.len() + 1));
            let b = boundary(&source, a + random.next(40));
            let mut mutated = String::new();
            match random.next(3) {
                0 => {
                    mutated.push_str(&source[..a]);
                    mutated.push_str(&source[b..]);
                }
                1 => {
                    mutated.push_str(&source[..b]);
                    mutated.push_str(&source[a..b]);
                    mutated.push_str(&source[b..]);
                }
                _ => {
                    mutated.push_str(&source[b..]);
                    mutated.push_str(&source[..a]);
                    mutated.push_str(&source[a..b]);
                }
            }
            let _ = render(&sword, &mutated);
            cases += 1;
        }
    }
    assert!(cases > 800, "{cases}");
}

#[test]
fn hostile_one_liners_are_errors_or_text() {
    let sword = Sword::default();
    let deep_parens = format!("@if({}1{})x@endif", "(".repeat(300), ")".repeat(300));
    let deep_lists = format!(
        "@foreach({}1{} as i)@endforeach",
        "[".repeat(300),
        "]".repeat(300)
    );
    let many_ifs = "@if(true)".repeat(2000) + &"@endif".repeat(2000);
    let unterminated = [
        "{{",
        "{{ name",
        "{{-- x",
        "@if(",
        "@if(true",
        "@foreach(items as",
        "@section('a'",
        "@verbatim x",
        "<x-",
        "<x-alert",
        "<x-alert class=\"",
        "@@",
        "@",
        "{{ ",
        "@{{",
        "@dump(",
        "@vite(",
        "@can(",
        "@include(",
        "@each(",
        "@extends(",
        "@props([",
        "@aware([",
        "\u{0}",
        "\u{feff}@if(true)x@endif",
        "@if(true)\u{1F600}@endif",
        "{{ 'é' }}",
    ];
    for source in
        unterminated
            .iter()
            .map(|s| (*s).to_owned())
            .chain([deep_parens, deep_lists, many_ifs])
    {
        let _ = render(&sword, &source);
    }
}

#[test]
fn engine_and_error_types_can_cross_threads() {
    fn assert_thread_safe<T: Send + Sync + 'static>() {}
    assert_thread_safe::<Sword>();
    assert_thread_safe::<Config>();
    assert_thread_safe::<AuthContext>();
    assert_thread_safe::<Error>();
    assert_thread_safe::<rust_avel_sword::ConfigError>();
    assert_thread_safe::<rust_avel_sword::ComponentError>();
    fn assert_error<T: std::error::Error>() {}
    assert_error::<Error>();
    assert_error::<rust_avel_sword::ConfigError>();
    assert_error::<rust_avel_sword::ComponentError>();
}
