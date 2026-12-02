//! Standalone, Blade-inspired HTML templates.
mod backend;
mod config;
mod error;
mod parser;
mod source_map;
pub use config::Config;
pub use error::Error;
use serde::Serialize;

/// A renderer with ordered template roots.
#[derive(Debug, Clone, Default)]
pub struct Sword {
    config: Config,
}
impl Sword {
    pub fn new(config: Config) -> Self {
        Self { config }
    }
    /// Render a source string with HTML escaping.
    pub fn render_source(
        &self,
        name: &str,
        source: &str,
        data: &impl Serialize,
    ) -> Result<String, Error> {
        backend::render(name, source, data, &self.config.roots, None)
    }
    /// Resolve a dotted view name under configured roots and render it.
    pub fn render(&self, name: &str, data: &impl Serialize) -> Result<String, Error> {
        if !valid_name(name) {
            return Err(Error::InvalidName(name.into()));
        }
        let relative = format!("{}.sword.html", name.replace('.', "/"));
        for root in &self.config.roots {
            let path = root.join(&relative);
            match std::fs::read_to_string(&path) {
                Ok(source) => {
                    return backend::render(name, &source, data, &self.config.roots, Some(path));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(source) => return Err(Error::Io { path, source }),
            }
        }
        Err(Error::NotFound(name.into()))
    }
}

#[cfg(feature = "laravel")]
pub mod laravel;

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}
