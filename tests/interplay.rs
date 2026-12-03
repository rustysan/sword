//! How the newer directive families behave together and inside the older ones.
use rust_avel_sword::{AuthContext, Config, Error, Sword};
use serde_json::json;

fn auth() -> AuthContext {
    AuthContext::authenticated()
        .guard("admin", false)
        .ability("edit", true)
        .ability("purge", false)
        .ability_for("update", 1, true)
        .ability_for("update", 2, false)
        .ability_for("update", 3, true)
}

fn render(source: &str) -> Result<String, Error> {
    Sword::new(Config::builder().environment("staging").build().unwrap()).render_source(
        "page",
        source,
        &json!({"auth": auth(), "rows": [{"id": 1}, {"id": 2}, {"id": 3}]}),
    )
}

fn views(files: &[(&str, &str)]) -> (Sword, std::path::PathBuf) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "sword-interplay-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    for (name, text) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let sword = Sword::new(
        Config::builder()
            .root(&root)
            .environment("staging")
            .build()
            .unwrap(),
    );
    (sword, root)
}

#[test]
fn loop_control_works_inside_access_and_environment_blocks() {
    let source = "@foreach(rows as row)\
        @can('update', row.id)\
            @env('staging')@if(row.id == 3)@break@endif[{{ row.id }}]@endenv\
        @else\
            @continue\
        @endcan\
    @endforeach";
    assert_eq!(render(source).unwrap(), "[1]");
}

#[test]
fn ranges_feed_per_record_checks() {
    assert_eq!(
        render("@foreach(1..=3 as i)@can('update', i)Y@else N@endcan @endforeach").unwrap(),
        "Y  N Y "
    );
}

#[test]
fn closers_must_match_their_openers() {
    for source in [
        "@auth x@endif",
        "@can('edit') x@endauth",
        "@env('staging') x@endproduction",
        "@production x@endenv",
        "@canany(['edit']) x@endcan",
        "@auth x@else y@else z@endauth",
        "@auth x@else y@elseauth z@endauth",
        "@guest x@elsecan('edit') y@else z@endguest@endguest",
    ] {
        assert!(
            matches!(render(source), Err(Error::Syntax { .. })),
            "{source}"
        );
    }
}

#[test]
fn nested_access_blocks_and_else_chains_pick_one_branch() {
    let source = "@auth('admin')A@elseauth('missing_ok')B@else C@endauth";
    // `missing_ok` is not recorded, so reaching it is an error and not a fall-through.
    assert!(
        render(source)
            .unwrap_err()
            .to_string()
            .contains("not recorded")
    );
    assert_eq!(
        render("@auth @can('edit') both @cannot('purge') nested @endcannot @endcan @endauth")
            .unwrap(),
        "  both  nested   "
    );
}

#[test]
fn production_and_environment_blocks_nest_with_loops() {
    assert_eq!(
        render("@foreach(rows as row)@production P@else S{{ row.id }}@endproduction @endforeach")
            .unwrap(),
        " S1  S2  S3 "
    );
}

#[test]
fn errors_inside_included_and_component_views_name_their_own_file_and_line() {
    let (sword, root) = views(&[
        (
            "page.sword.html",
            "<p>top</p>\n@include('partial')\n<x-card :auth-ok=\"true\">body</x-card>",
        ),
        (
            "partial.sword.html",
            "line one\nline two\n@can('missing') hidden @endcan",
        ),
        (
            "components/card.sword.html",
            "<div>\n@auth\nok\n@endauth\n{{ undefined_thing }}\n</div>",
        ),
    ]);
    let data = json!({"auth": auth()});
    let error = sword.render("page", &data).unwrap_err().to_string();
    assert!(error.starts_with("partial:3"), "{error}");
    assert!(error.contains("not recorded"), "{error}");

    // Without the failing include, the component's own failure is located in its file.
    let (sword2, root2) = views(&[
        ("page.sword.html", "a\n\n<x-card>body</x-card>"),
        (
            "components/card.sword.html",
            "<div>\n@auth\nok\n@endauth\n{{ undefined_thing }}\n</div>",
        ),
    ]);
    let error = sword2.render("page", &data).unwrap_err().to_string();
    assert!(
        error.contains("components.card:5") || error.contains("card:5"),
        "{error}"
    );
    std::fs::remove_dir_all(root).ok();
    std::fs::remove_dir_all(root2).ok();
}

#[test]
fn syntax_errors_in_a_dependency_name_that_dependency() {
    let (sword, root) = views(&[
        ("page.sword.html", "ok\n@include('broken')"),
        ("broken.sword.html", "fine\n@auth x"),
    ]);
    let error = sword
        .render("page", &json!({"auth": auth()}))
        .unwrap_err()
        .to_string();
    std::fs::remove_dir_all(root).ok();
    assert!(error.contains("broken"), "{error}");
}

#[cfg(feature = "dump")]
#[test]
fn dump_works_in_loops_and_escapes_what_it_shows() {
    let sword = Sword::new(
        Config::builder()
            .environment("local")
            .dump(true)
            .build()
            .unwrap(),
    );
    let out = sword
        .render_source(
            "page",
            "@foreach(rows as row)@dump(row, ['id'])@endforeach",
            &json!({"rows": [{"id": "<1>", "secret": "s"}, {"id": 2, "secret": "t"}]}),
        )
        .unwrap();
    assert_eq!(out.matches("sword-dump").count(), 2);
    assert!(out.contains("&lt;1&gt;") && !out.contains("<1>"));
    assert!(!out.contains(">s<") && !out.contains("secret"));
}
