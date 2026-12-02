use std::path::PathBuf;

/// Locations searched in order for Sword templates.
#[derive(Debug, Clone)]
pub struct Config {
    pub roots: Vec<PathBuf>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            roots: vec![PathBuf::from("resources/views")],
        }
    }
}
impl Config {
    /// Read configuration once at application startup.
    pub fn from_env() -> Self {
        std::env::var_os("SWORD_VIEWS").map_or_else(Self::default, |root| Self {
            roots: vec![root.into()],
        })
    }
}
