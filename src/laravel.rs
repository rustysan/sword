//! Laravel Rust integration. Register [`SwordServiceProvider`] during bootstrap.
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::view::{Engine, Html, Template, TemplateError};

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
        if template.block().is_some()
            || template.is_plain_text()
            || !template.data_layers().markup.is_empty()
        {
            return Err(TemplateError::new(
                "Sword does not support fragments, plain text, or trusted view markup",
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
        let rendered =
            crate::backend::render_with_loader(template.name(), &source, &data, move |name| {
                let file = finder.find_with(name, &["sword.html"]).map_err(|e| {
                    minijinja::Error::new(minijinja::ErrorKind::TemplateNotFound, e.to_string())
                })?;
                file.contents()
                    .map(|source| Some(source.into_owned()))
                    .map_err(|e| {
                        minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, e.to_string())
                    })
            })
            .map_err(|error| {
                let line = match &error {
                    crate::Error::Syntax { line, .. } | crate::Error::Render { line, .. } => *line,
                    _ => 1,
                };
                TemplateError::new(error.to_string(), template.path())
                    .line(line)
                    .contents(source.clone())
                    .caused_by(error)
            })?;
        Ok(Html::raw(rendered))
    }
}
