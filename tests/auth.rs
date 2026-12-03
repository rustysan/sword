//! Tests for auth.
use rust_avel_sword::{AuthContext, Error, Sword};
use serde_json::json;

fn render(source: &str, auth: &AuthContext) -> Result<String, Error> {
    Sword::default().render_source("page", source, &json!({ "auth": auth, "post": {"id": 7} }))
}

fn user() -> AuthContext {
    AuthContext::authenticated()
        .guard("admin", false)
        .guard("api", true)
        .ability("create", true)
        .ability("purge", false)
        .ability_for("update", 7, true)
        .ability_for("update", 8, false)
        .ability_for("slug", "a-b", true)
        .ability_for("slug", 7, false)
}

#[test]
fn auth_and_guest_follow_the_default_guard() {
    let source = "@auth in @endauth|@guest out @endguest";
    assert_eq!(render(source, &user()).unwrap(), " in |");
    assert_eq!(
        render(source, &AuthContext::guest()).unwrap(),
        "|\u{20}out "
    );
}

#[test]
fn named_guards() {
    assert_eq!(
        render(
            "@auth('admin')A@endauth@auth('api')B@endauth@guest('admin')C@endguest",
            &user()
        )
        .unwrap(),
        "BC"
    );
}

#[test]
fn else_forms_chain() {
    let source = "@auth('admin')a@elseauth('api')b@else c@endauth";
    assert_eq!(render(source, &user()).unwrap(), "b");
    assert_eq!(
        render("@guest x@elseguest('api')y@else z@endguest", &user()).unwrap(),
        " z"
    );
    assert_eq!(
        render("@can('purge')p@elsecan('create')c@else n@endcan", &user()).unwrap(),
        "c"
    );
    assert_eq!(
        render("@cannot('create')x@elsecannot('purge')y@endcannot", &user()).unwrap(),
        "y"
    );
    assert_eq!(
        render(
            "@canany(['purge'])x@elsecanany(['purge', 'create'])y@endcanany",
            &user()
        )
        .unwrap(),
        "y"
    );
}

#[test]
fn can_with_subjects_and_expressions() {
    assert_eq!(
        render("@can('update', post.id)yes@endcan", &user()).unwrap(),
        "yes"
    );
    assert_eq!(
        render("@cannot('update', 8)no@endcannot", &user()).unwrap(),
        "no"
    );
    assert_eq!(
        render("@can('slug', 'a-b')ok@endcan", &user()).unwrap(),
        "ok"
    );
    assert_eq!(
        render("@canany(['slug', 'update'], post.id)ok@endcanany", &user()).unwrap(),
        "ok"
    );
}

#[test]
fn unrecorded_checks_are_errors_not_defaults() {
    for source in [
        "@auth('nope')x@endauth",
        "@can('missing')x@endcan",
        "@cannot('missing')x@endcannot",
        "@can('update', 99)x@endcan",
        "@can('create', 1)x@endcan",
        "@canany(['create', 'missing'])x@endcanany",
    ] {
        let error = render(source, &user()).unwrap_err().to_string();
        assert!(error.contains("not recorded"), "{source}: {error}");
    }
    let error = Sword::default()
        .render_source("page", "@auth x@endauth", &json!({}))
        .unwrap_err()
        .to_string();
    assert!(error.contains("no auth context"), "{error}");
    let error = Sword::default()
        .render_source("page", "@guest x@endguest", &json!({"auth": "yes"}))
        .unwrap_err()
        .to_string();
    assert!(error.contains("not an AuthContext"), "{error}");
}

#[test]
fn subjects_must_be_strings_or_integers() {
    let error = render("@can('update', post)x@endcan", &user())
        .unwrap_err()
        .to_string();
    assert!(error.contains("string or an integer"), "{error}");
}

#[test]
fn auth_in_text_and_syntax_errors() {
    assert_eq!(
        render("me@auth.com @authors @can @cannot", &user()).unwrap(),
        "me@auth.com @authors @can @cannot"
    );
    for source in [
        "@endauth",
        "@auth x@endguest",
        "@auth x@elsecan('a')y@endauth@can('a')",
        "@can('a', 1, 2)x@endcan",
        "@auth('a', 'b')x@endauth",
        "@auth x@else a@elseauth y@endauth",
        "@can() x@endcan",
    ] {
        assert!(
            matches!(render(source, &user()), Err(Error::Syntax { .. })),
            "{source}"
        );
    }
}

#[test]
fn works_inside_loops_with_per_record_checks() {
    let auth = user()
        .ability_for("update", 1, true)
        .ability_for("update", 2, false);
    let out = Sword::default()
        .render_source(
            "page",
            "@foreach(rows as row)@can('update', row.id){{ row.id }}@else-@endcan @endforeach",
            &json!({"auth": auth, "rows": [{"id": 1}, {"id": 2}]}),
        )
        .unwrap();
    assert_eq!(out, "1 - ");
}
