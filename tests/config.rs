//! Tests for config.
use rust_avel_sword::{
    CACHE_CAPACITY_ENV, Config, ConfigBuilder, ConfigError, MAX_CACHE_CAPACITY, Sword, VIEWS_ENV,
};
use serde_json::json;
use std::{collections::HashMap, ffi::OsString, path::PathBuf};

fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, OsString> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), OsString::from(*v)))
        .collect();
    move |name| map.get(name).cloned()
}

fn build(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
    ConfigBuilder::from_vars(vars(pairs))?.build()
}

#[test]
fn defaults_are_conservative_and_valid() {
    let config = Config::default();
    assert_eq!(config.roots(), [PathBuf::from("resources/views")]);
    assert_eq!(config.cache_capacity(), 128);
    assert_eq!(build(&[]).unwrap(), config);
    assert_eq!(Config::builder().build().unwrap(), config);
}

#[test]
fn environment_values_seed_the_configuration() {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let views = format!("views/a{sep}views/b");
    let config = build(&[(VIEWS_ENV, &views), (CACHE_CAPACITY_ENV, " 16 ")]).unwrap();
    assert_eq!(
        config.roots(),
        [PathBuf::from("views/a"), PathBuf::from("views/b")]
    );
    assert_eq!(config.cache_capacity(), 16);
}

#[test]
fn programmatic_values_override_the_environment() {
    let env = [(VIEWS_ENV, "from/env"), (CACHE_CAPACITY_ENV, "16")];
    let config = ConfigBuilder::from_vars(vars(&env))
        .unwrap()
        .root("explicit/one")
        .root("explicit/two")
        .cache_capacity(4)
        .build()
        .unwrap();
    assert_eq!(
        config.roots(),
        [PathBuf::from("explicit/one"), PathBuf::from("explicit/two")]
    );
    assert_eq!(config.cache_capacity(), 4);
    let replaced = ConfigBuilder::from_vars(vars(&env))
        .unwrap()
        .roots(["only"])
        .build()
        .unwrap();
    assert_eq!(replaced.roots(), [PathBuf::from("only")]);
    assert_eq!(replaced.cache_capacity(), 16);
}

#[test]
fn invalid_limits_are_typed_errors() {
    assert_eq!(
        Config::builder().roots(Vec::<PathBuf>::new()).build(),
        Err(ConfigError::NoRoots)
    );
    assert_eq!(
        Config::builder().roots(["ok", ""]).build(),
        Err(ConfigError::EmptyRoot)
    );
    assert_eq!(build(&[(VIEWS_ENV, "")]), Err(ConfigError::EmptyRoot));
    assert_eq!(
        Config::builder()
            .cache_capacity(MAX_CACHE_CAPACITY + 1)
            .build(),
        Err(ConfigError::CacheCapacityTooLarge {
            value: MAX_CACHE_CAPACITY + 1,
            max: MAX_CACHE_CAPACITY
        })
    );
    assert_eq!(
        build(&[(CACHE_CAPACITY_ENV, "many")]),
        Err(ConfigError::NotANumber(CACHE_CAPACITY_ENV))
    );
    assert_eq!(
        build(&[(CACHE_CAPACITY_ENV, "-1")]),
        Err(ConfigError::NotANumber(CACHE_CAPACITY_ENV))
    );
    assert!(
        Config::builder()
            .cache_capacity(MAX_CACHE_CAPACITY)
            .build()
            .is_ok()
    );
    assert_eq!(
        Config::builder()
            .cache_capacity(0)
            .build()
            .unwrap()
            .cache_capacity(),
        0
    );
}

#[test]
fn errors_name_the_variable_but_never_its_value() {
    let error = build(&[(CACHE_CAPACITY_ENV, "hunter2-secret")]).unwrap_err();
    let message = error.to_string();
    assert!(message.contains(CACHE_CAPACITY_ENV), "{message}");
    assert!(!message.contains("hunter2"), "{message}");
}

#[cfg(unix)]
#[test]
fn non_unicode_capacity_is_rejected() {
    use std::os::unix::ffi::OsStringExt;
    let bad = OsString::from_vec(vec![0xff, 0xfe]);
    let result = ConfigBuilder::from_vars(|name| (name == CACHE_CAPACITY_ENV).then(|| bad.clone()));
    assert_eq!(
        result.unwrap_err(),
        ConfigError::NotUnicode(CACHE_CAPACITY_ENV)
    );
}

#[test]
fn renderer_uses_the_configured_cache_capacity() {
    let sword = Sword::new(Config::builder().cache_capacity(7).build().unwrap());
    assert_eq!(sword.cache_stats().capacity, 7);
    assert_eq!(
        sword.clone().with_cache_capacity(0).cache_stats().capacity,
        0
    );
    let capped = Sword::default().with_cache_capacity(usize::MAX);
    assert_eq!(capped.cache_stats().capacity, MAX_CACHE_CAPACITY);
}

#[test]
fn renderer_and_config_are_send_sync_and_cloneable() {
    fn check<T: Send + Sync + Clone + 'static>() {}
    check::<Sword>();
    check::<Config>();
}

#[tokio::test]
async fn blocking_render_runs_on_a_blocking_thread() {
    let sword = Sword::default();
    let html = tokio::task::spawn_blocking(move || {
        sword.render_source("async", "Hi {{ name }}", &json!({"name": "<Ada>"}))
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(html, "Hi &lt;Ada&gt;");
}
