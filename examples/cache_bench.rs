//! A rough timing of cold and cached renders. Pass the showcase `resources/views` path:
//! `cargo run --release --example cache_bench -- path/to/resources/views`.
use rust_avel_sword::{Config, Sword};
use serde_json::json;
use std::{hint::black_box, path::PathBuf, time::Instant};

fn main() {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .expect("pass showcase resources/views path");
    let data = json!({
        "name":"<Ada>", "is_admin":true, "note":null,
        "orders":[{"reference":"ORD-1042","status":"processing","total":48,"customer":{"name":"Rana"}},{"reference":"ORD-1043","status":"shipped","total":96,"customer":{"name":"Sam"}},{"reference":"ORD-1044","status":"pending","total":24,"customer":{"name":"Omar"}}],
        "empty_orders":[],"errors":{"email":["Please enter a valid email address."]},
        "form_errors":{"login":{"email":["Login email <not found>."]}},
        "groups":[{"name":"Current","items":["One","Two"]},{"name":"Archived","items":[]}], "__sword_csrf":"benchmark-token"
    });
    let config = Config::builder().roots(vec![root]).build().unwrap();
    let start = Instant::now();
    for _ in 0..30 {
        black_box(
            Sword::new(config.clone())
                .render("sword-showcase.index", &data)
                .unwrap(),
        );
    }
    let cold = start.elapsed().as_secs_f64() * 1_000.0 / 30.0;
    let sword = Sword::new(config);
    black_box(sword.render("sword-showcase.index", &data).unwrap());
    let start = Instant::now();
    for _ in 0..200 {
        black_box(sword.render("sword-showcase.index", &data).unwrap());
    }
    let warm = start.elapsed().as_secs_f64() * 1_000.0 / 200.0;
    println!(
        "cold mean: {cold:.3} ms (30 new renderers); repeated mean: {warm:.3} ms (200 renders)"
    );
}
