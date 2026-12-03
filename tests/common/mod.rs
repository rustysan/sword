//! Helpers shared by the Laravel adapter tests, in the shape Laravel Rust's package guide uses:
//! a fresh application per test, built from `for_testing`.
#![cfg(feature = "laravel")]
#![allow(dead_code)]

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use rust_avel_sword::laravel::SwordServiceProvider;
use std::path::{Path, PathBuf};

/// The checked-in fixture application (`tests/fixtures/app`).
pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app")
}

/// A testing application rooted at `root`, with no providers yet.
pub fn app(root: impl AsRef<Path>) -> ApplicationBuilder {
    Application::configure().for_testing(root)
}

/// A testing application rooted at `root` with the default Sword provider.
pub fn configure(root: impl AsRef<Path>) -> ApplicationBuilder {
    app(root).with_providers(|providers| {
        providers.add(SwordServiceProvider::new());
    })
}

/// A scratch application directory holding one view, removed with [`Scratch::drop`].
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str, views: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("sword-{name}-{}", std::process::id()));
        let dir = root.join("resources/views");
        std::fs::create_dir_all(&dir).unwrap();
        for (file, source) in views {
            std::fs::write(dir.join(file), source).unwrap();
        }
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}
