use std::{ffi::OsString, path::PathBuf};

/// Environment variable holding template roots, separated like `PATH`.
pub const VIEWS_ENV: &str = "SWORD_VIEWS";
/// Environment variable holding the template cache capacity.
pub const CACHE_CAPACITY_ENV: &str = "SWORD_CACHE_CAPACITY";
/// Default number of cached templates.
pub const DEFAULT_CACHE_CAPACITY: usize = 128;
/// Largest accepted cache capacity. The limit counts templates, not bytes.
pub const MAX_CACHE_CAPACITY: usize = 100_000;

/// Validated renderer configuration.
///
/// Build one with [`Config::builder`], [`Config::from_env`], or [`Config::default`]. Every
/// constructor validates its limits, so a `Config` is always usable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    roots: Vec<PathBuf>,
    cache_capacity: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            roots: vec![PathBuf::from("resources/views")],
            cache_capacity: DEFAULT_CACHE_CAPACITY,
        }
    }
}

impl Config {
    /// Start a builder with conservative defaults.
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::default()
    }

    /// Read `SWORD_VIEWS` and `SWORD_CACHE_CAPACITY` once, at application startup.
    ///
    /// Unset variables keep the defaults. Do not call this on a request path; use
    /// [`ConfigBuilder::from_env`] to override the result programmatically.
    pub fn from_env() -> Result<Self, ConfigError> {
        ConfigBuilder::from_env()?.build()
    }

    /// Template roots, searched in order.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Maximum number of cached templates; zero disables the cache.
    pub fn cache_capacity(&self) -> usize {
        self.cache_capacity
    }
}

/// Builds a [`Config`]. Values set on the builder override environment-derived ones.
#[derive(Debug, Clone, Default)]
pub struct ConfigBuilder {
    env_roots: Option<Vec<PathBuf>>,
    roots: Option<Vec<PathBuf>>,
    cache_capacity: Option<usize>,
}

impl ConfigBuilder {
    /// Seed the builder from the process environment. See [`Config::from_env`].
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_vars(|name| std::env::var_os(name))
    }

    /// Seed the builder from a variable source, which keeps tests off the process
    /// environment.
    pub fn from_vars(get: impl Fn(&str) -> Option<OsString>) -> Result<Self, ConfigError> {
        let mut builder = Self::default();
        if let Some(value) = get(VIEWS_ENV) {
            builder.env_roots = Some(std::env::split_paths(&value).collect());
        }
        if let Some(value) = get(CACHE_CAPACITY_ENV) {
            let value = value
                .into_string()
                .map_err(|_| ConfigError::NotUnicode(CACHE_CAPACITY_ENV))?;
            builder.cache_capacity = Some(
                value
                    .trim()
                    .parse()
                    .map_err(|_| ConfigError::NotANumber(CACHE_CAPACITY_ENV))?,
            );
        }
        Ok(builder)
    }

    /// Append a template root. The first explicit root replaces any environment roots.
    pub fn root(mut self, root: impl Into<PathBuf>) -> Self {
        self.roots.get_or_insert_with(Vec::new).push(root.into());
        self
    }

    /// Replace all roots, including environment-derived ones.
    pub fn roots(mut self, roots: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        self.roots = Some(roots.into_iter().map(Into::into).collect());
        self
    }

    /// Set the cache capacity; zero disables caching.
    pub fn cache_capacity(mut self, capacity: usize) -> Self {
        self.cache_capacity = Some(capacity);
        self
    }

    /// Validate the limits and build the configuration.
    pub fn build(self) -> Result<Config, ConfigError> {
        let defaults = Config::default();
        let roots = self.roots.or(self.env_roots).unwrap_or(defaults.roots);
        if roots.is_empty() {
            return Err(ConfigError::NoRoots);
        }
        if roots.iter().any(|root| root.as_os_str().is_empty()) {
            return Err(ConfigError::EmptyRoot);
        }
        let cache_capacity = self.cache_capacity.unwrap_or(defaults.cache_capacity);
        if cache_capacity > MAX_CACHE_CAPACITY {
            return Err(ConfigError::CacheCapacityTooLarge {
                value: cache_capacity,
                max: MAX_CACHE_CAPACITY,
            });
        }
        Ok(Config {
            roots,
            cache_capacity,
        })
    }
}

/// An invalid Sword configuration. Messages never include variable values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    #[error("at least one template root is required")]
    NoRoots,
    #[error("template roots must not be empty paths")]
    EmptyRoot,
    #[error("cache capacity {value} exceeds the maximum of {max}")]
    CacheCapacityTooLarge { value: usize, max: usize },
    #[error("{0} must be valid unicode")]
    NotUnicode(&'static str),
    #[error("{0} must be a non-negative whole number")]
    NotANumber(&'static str),
}
