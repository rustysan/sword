//! Standalone, Blade-inspired HTML templates.
mod backend;
mod cache;
mod config;
mod error;
mod parser;
mod source_map;
pub use cache::CacheStats;
pub use config::Config;
pub use error::Error;
use serde::Serialize;

/// A renderer with ordered template roots.
#[derive(Debug, Clone)]
pub struct Sword {
    config: Config,
    cache: std::sync::Arc<cache::Cache>,
}
impl Sword {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            cache: std::sync::Arc::new(cache::Cache::new(128)),
        }
    }
    /// Set the maximum number of cached templates; zero disables caching.
    pub fn with_cache_capacity(mut self, capacity: usize) -> Self {
        self.cache = std::sync::Arc::new(cache::Cache::new(capacity));
        self
    }
    /// Return cache counters and the current entry count.
    pub fn cache_stats(&self) -> CacheStats {
        self.cache.stats()
    }
    /// Render a source string with HTML escaping.
    pub fn render_source(
        &self,
        name: &str,
        source: &str,
        data: &impl Serialize,
    ) -> Result<String, Error> {
        backend::render(
            name,
            source,
            data,
            &self.config.roots,
            None,
            self.cache.clone(),
        )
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
                    return backend::render(
                        name,
                        &source,
                        data,
                        &self.config.roots,
                        Some(path),
                        self.cache.clone(),
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(source) => return Err(Error::Io { path, source }),
            }
        }
        Err(Error::NotFound(name.into()))
    }
}

impl Default for Sword {
    fn default() -> Self {
        Self::new(Config::default())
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
