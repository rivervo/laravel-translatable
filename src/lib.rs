//! Translatable model attributes for Laravel Rust: a port of
//! [spatie/laravel-translatable](https://github.com/spatie/laravel-translatable).
//!
//! Translations are stored as JSON, `{"en":"Hello","nl":"Hallo"}`, exactly as the PHP package
//! stores them, so a database shared with a PHP application reads the same. See the
//! [README](https://github.com/rivervo/laravel-translatable) for the guide.

mod config;
mod error;
pub mod events;
mod has_translations;
mod provider;
mod query;
mod translations;

pub use crate::config::{MissingKeyCallback, MissingTranslation, TranslatableConfig, locale, set_locale};
pub use crate::error::AttributeIsNotTranslatable;
pub use crate::has_translations::{AllTranslations, HasTranslations};
pub use crate::provider::TranslatableServiceProvider;
pub use crate::query::{
    where_json_contains_locale, where_json_contains_locales, where_locale, where_locales, where_translation_like,
};
pub use crate::translations::{Translations, TranslationsField};

/// Implements [`HasTranslations`] for a model, listing its translatable fields as PHP's
/// `$translatable` property does. Each field is a [`Translations`] or an
/// `Option<Translations>`:
///
/// ```ignore
/// use laravel_translatable::{Translations, translatable};
///
/// #[model]
/// pub struct NewsItem {
///     pub id: i64,
///     pub name: Translations,
///     pub summary: Option<Translations>,
/// }
///
/// translatable!(NewsItem { name, summary });
/// ```
#[macro_export]
macro_rules! translatable {
    ($model:ty { $($field:ident),+ $(,)? }) => {
        impl $crate::HasTranslations for $model {
            fn translatable_attributes() -> &'static [&'static str] {
                &[$(stringify!($field)),+]
            }

            fn translations_field(&self, key: &str) -> ::core::option::Option<&dyn $crate::TranslationsField> {
                match key {
                    $(stringify!($field) => ::core::option::Option::Some(&self.$field),)+
                    _ => ::core::option::Option::None,
                }
            }

            fn translations_field_mut(
                &mut self,
                key: &str,
            ) -> ::core::option::Option<&mut dyn $crate::TranslationsField> {
                match key {
                    $(stringify!($field) => ::core::option::Option::Some(&mut self.$field),)+
                    _ => ::core::option::Option::None,
                }
            }
        }
    };
}
