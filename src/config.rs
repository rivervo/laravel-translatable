//! The package's settings: the PHP package's `Translatable` class, plus the application locales
//! it reads from `config/app.php`.

use std::fmt;
use std::sync::Arc;

use laravel::config::Section;
use serde_json::Value;

const LOCALE_KEY: &str = "laravel_translatable.locale";

/// What the missing-key callback is told when a translation is missing for the requested locale:
/// the arguments of PHP's `missingKeyCallback`.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingTranslation {
    /// The model's type name, such as `app::models::NewsItem`. PHP passes the model itself.
    pub model: &'static str,
    /// The translatable attribute, such as `name`.
    pub key: String,
    /// The locale that was asked for.
    pub locale: String,
    /// The translation that will be returned: the fallback's, or `null` or `""`.
    pub translation: Value,
    /// The locale whose translation will be returned.
    pub fallback_locale: String,
}

type Callback = dyn Fn(&MissingTranslation) -> Option<String> + Send + Sync;

/// A callback that runs when a translation is missing, as the PHP package's
/// `missingKeyCallback`. Returning `Some(text)` replaces the translation; returning `None` keeps
/// it.
#[derive(Clone)]
pub struct MissingKeyCallback(Arc<Callback>);

impl MissingKeyCallback {
    /// Wraps a closure.
    pub fn new(callback: impl Fn(&MissingTranslation) -> Option<String> + Send + Sync + 'static) -> Self {
        Self(Arc::new(callback))
    }

    pub(crate) fn call(&self, missing: &MissingTranslation) -> Option<String> {
        (self.0)(missing)
    }
}

impl fmt::Debug for MissingKeyCallback {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MissingKeyCallback")
    }
}

/// The package's settings, the properties of the PHP package's `Translatable` class, plus the
/// application locales it reads from `config/app.php`:
///
/// ```ignore
/// use laravel_translatable::TranslatableConfig;
///
/// Application::configure()
///     .with_config(|config, _| {
///         let translatable = config.section_mut::<TranslatableConfig>();
///         translatable.fallback_locale = Some("en".to_owned());
///         translatable.fallback_any = true;
///     })
/// ```
///
/// [`TranslatableServiceProvider`](crate::TranslatableServiceProvider) offers the same settings
/// with PHP's method names: `fallback`, `allow_null_for_translation` and so on.
#[derive(Debug, Clone, Section)]
pub struct TranslatableConfig {
    /// The application's locale, read from `APP_LOCALE` as Laravel's `app.locale`. `en` by
    /// default. [`set_locale`](crate::set_locale) changes it for the current request.
    #[env("APP_LOCALE", default = "en")]
    pub locale: String,

    /// The application's fallback locale, read from `APP_FALLBACK_LOCALE` as Laravel's
    /// `app.fallback_locale`. `en` by default. Used when
    /// [`fallback_locale`](Self::fallback_locale) isn't set.
    #[env("APP_FALLBACK_LOCALE", default = "en")]
    pub app_fallback_locale: String,

    /// If a translation has not been set for a given locale, use this locale instead:
    /// `Translatable::$fallbackLocale`. `None` uses
    /// [`app_fallback_locale`](Self::app_fallback_locale).
    pub fallback_locale: Option<String>,

    /// If a translation has not been set for a given locale and the fallback locale, any other
    /// locale will be chosen instead: `Translatable::$fallbackAny`.
    #[section(default = false)]
    pub fallback_any: bool,

    /// Called when a translation is missing for the requested locale:
    /// `Translatable::$missingKeyCallback`.
    pub missing_key_callback: Option<MissingKeyCallback>,

    /// Keep `null` translations instead of leaving them out:
    /// `Translatable::$allowNullForTranslation`. Also makes a missing translation `null` rather
    /// than `""`.
    #[section(default = false)]
    pub allow_null_for_translation: bool,

    /// Keep `""` translations instead of leaving them out:
    /// `Translatable::$allowEmptyStringForTranslation`.
    #[section(default = false)]
    pub allow_empty_string_for_translation: bool,

    /// The locales [`where_translation_like`](crate::where_translation_like) searches when none
    /// are passed: `Translatable::$locales`. Empty searches the current locale.
    #[section(default = Vec::new())]
    pub locales: Vec<String>,
}

/// The section of the application handling the current request, job, or command, or the
/// defaults when the provider isn't registered or no application is running.
pub(crate) fn current() -> TranslatableConfig {
    if laravel::context::Context::current().is_none() {
        return TranslatableConfig::default();
    }

    laravel::config()
        .get::<TranslatableConfig>()
        .cloned()
        .unwrap_or_default()
}

/// The current locale: the one [`set_locale`] set for this request, job, or command, or else
/// `APP_LOCALE`. Laravel's `App::getLocale()`, which the PHP package reads as `config('app.locale')`.
#[must_use]
pub fn locale() -> String {
    if laravel::context::Context::current().is_some()
        && let Some(locale) = laravel::context::get_hidden::<String>(LOCALE_KEY)
    {
        return locale;
    }

    current().locale
}

/// Sets the current locale for the rest of the request, job, or command, as Laravel's
/// `App::setLocale()`. A middleware is a good place to call it:
///
/// ```ignore
/// #[middleware]
/// pub async fn localize(request: Request, next: Next) -> Response {
///     if let Some(locale) = request.header("Accept-Language") {
///         laravel_translatable::set_locale(&locale[..2]);
///     }
///
///     next.run(request).await
/// }
/// ```
///
/// # Panics
///
/// Panics outside a request, a job, a command, or an `Application::scope`.
pub fn set_locale(locale: &str) {
    laravel::context::add_hidden(LOCALE_KEY, locale);
}
