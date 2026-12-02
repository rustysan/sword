//! Laravel Rust integration. Register [`SwordServiceProvider`] during bootstrap.
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::view::{Engine, Html, Template, TemplateError};

static CACHE: std::sync::OnceLock<std::sync::Arc<crate::cache::Cache>> = std::sync::OnceLock::new();

fn cache() -> std::sync::Arc<crate::cache::Cache> {
    CACHE
        .get_or_init(|| std::sync::Arc::new(crate::cache::Cache::new(128)))
        .clone()
}

/// Return statistics for the Laravel adapter's shared in-memory cache.
pub fn cache_stats() -> crate::CacheStats {
    cache().stats()
}

/// Registers the Sword engine for `.sword.html` views.
pub struct SwordServiceProvider;
impl ServiceProvider for SwordServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().engine("sword.html", SwordEngine);
    }
}

struct SwordEngine;
impl Engine for SwordEngine {
    fn render(&self, template: &Template<'_>) -> laravel::Result<Html> {
        let source = template.source()?;
        if template.block().is_some() || template.is_plain_text() {
            return Err(TemplateError::new(
                "Sword does not support fragments or plain text",
                template.path(),
            )
            .into());
        }
        let mut data = template.data();
        data.remove("__sword_csrf");
        if let Some(session) = template.session() {
            data.insert("__sword_csrf".into(), session.token().into());
        }
        let finder = template.finder().clone();
        let cache = cache();
        // `View::with_html` markup arrives as strings in the merged data and must not be escaped.
        let trusted: Vec<String> = template
            .data_layers()
            .markup
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        let span = tracing::debug_span!("sword.render", view = template.name(), source = "laravel");
        let _entered = span.enter();
        let started = std::time::Instant::now();
        let rendered = crate::backend::render_with_loader(
            template.name(),
            &source,
            &data,
            Some(template.path().to_path_buf()),
            cache,
            &trusted,
            move |name| {
                let file = match finder.find_with(name, &["sword.html"]) {
                    Ok(file) => file,
                    // A missing view is an answer, not a failure: `@includeIf` and
                    // `@includeFirst` ask for it, and a plain `@include` reports it.
                    Err(laravel::view::ViewError::NotFound { .. }) => return Ok(None),
                    Err(e) => {
                        return Err(minijinja::Error::new(
                            minijinja::ErrorKind::TemplateNotFound,
                            e.to_string(),
                        ));
                    }
                };
                let path = file.path.clone();
                file.contents()
                    .map(|source| {
                        Some(crate::backend::TemplateSource {
                            text: source.into_owned(),
                            path: Some(path),
                        })
                    })
                    .map_err(|e| {
                        minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, e.to_string())
                    })
            },
        )
        .inspect(|html| crate::record_success(html, started))
        .inspect_err(|error| crate::record_failure(error, started))
        .map_err(|error| {
            let (failed_name, line) = match &error {
                crate::Error::Syntax { template, line, .. }
                | crate::Error::Render { template, line, .. } => {
                    (Some(template.as_str()), Some(*line))
                }
                crate::Error::RenderUnlocated { template, .. } => (Some(template.as_str()), None),
                _ => (None, None),
            };
            let dependency = failed_name
                .filter(|name| *name != template.name())
                .and_then(|name| template.finder().find_with(name, &["sword.html"]).ok());
            let path = dependency
                .as_ref()
                .map_or_else(|| template.path().to_path_buf(), |file| file.path.clone());
            let contents = dependency
                .and_then(|file| file.contents().ok())
                .unwrap_or_else(|| source.clone());
            let mut mapped = TemplateError::new(error.to_string(), path).contents(contents);
            if let Some(line) = line {
                mapped = mapped.line(line);
            }
            mapped.caused_by(error)
        })?;
        Ok(Html::raw(rendered))
    }
}
