//! The service provider: `TranslatableServiceProvider`, with the settings of PHP's `Translatable`
//! class.

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

use crate::config::{MissingKeyCallback, MissingTranslation, TranslatableConfig};

/// Registers the [`TranslatableConfig`] section. Its methods are those of PHP's `Translatable`
/// class, which applications call in a service provider:
///
/// ```ignore
/// use laravel_translatable::TranslatableServiceProvider;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(
///             TranslatableServiceProvider::new()
///                 .fallback(Some("en"), false, None)
///                 .allow_empty_string_for_translation(true),
///         );
///     })
/// ```
#[derive(Debug, Clone, Default)]
pub struct TranslatableServiceProvider {
    fallback: Option<(Option<String>, bool, Option<MissingKeyCallback>)>,
    allow_null: Option<bool>,
    allow_empty: Option<bool>,
    locales: Option<Vec<String>>,
}

impl TranslatableServiceProvider {
    /// Creates the provider.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the fallback locale, whether any locale may be the fallback, and the missing-key
    /// callback: `Translatable::fallback($fallbackLocale, $fallbackAny, $missingKeyCallback)`.
    #[must_use]
    pub fn fallback<F>(
        mut self,
        fallback_locale: Option<&str>,
        fallback_any: bool,
        missing_key_callback: Option<F>,
    ) -> Self
    where
        F: Fn(&MissingTranslation) -> Option<String> + Send + Sync + 'static,
    {
        self.fallback = Some((
            fallback_locale.map(str::to_owned),
            fallback_any,
            missing_key_callback.map(MissingKeyCallback::new),
        ));
        self
    }

    /// Keeps `null` translations: `Translatable::allowNullForTranslation`.
    #[must_use]
    pub fn allow_null_for_translation(mut self, allow: bool) -> Self {
        self.allow_null = Some(allow);
        self
    }

    /// Keeps `""` translations: `Translatable::allowEmptyStringForTranslation`.
    #[must_use]
    pub fn allow_empty_string_for_translation(mut self, allow: bool) -> Self {
        self.allow_empty = Some(allow);
        self
    }

    /// The locales `where_translation_like` searches by default: `Translatable::locales`.
    #[must_use]
    pub fn locales<S: Into<String>>(mut self, locales: impl IntoIterator<Item = S>) -> Self {
        self.locales = Some(locales.into_iter().map(Into::into).collect());
        self
    }
}

impl ServiceProvider for TranslatableServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);

        let section = config.section_mut::<TranslatableConfig>();
        if let Some((fallback_locale, fallback_any, callback)) = &self.fallback {
            section.fallback_locale.clone_from(fallback_locale);
            section.fallback_any = *fallback_any;
            section.missing_key_callback.clone_from(callback);
        }
        if let Some(allow) = self.allow_null {
            section.allow_null_for_translation = allow;
        }
        if let Some(allow) = self.allow_empty {
            section.allow_empty_string_for_translation = allow;
        }
        if let Some(locales) = &self.locales {
            section.locales.clone_from(locales);
        }
    }
}
