//! The package's event: `Spatie\Translatable\Events\TranslationHasBeenSetEvent`.

use laravel::event::Event;
use serde_json::Value;

/// A translation was set on a model: `TranslationHasBeenSetEvent`. A listener names the model's
/// type: `Event<TranslationHasBeenSet<NewsItem>>`.
///
/// It is dispatched by [`set_translation`](crate::HasTranslations::set_translation) and the
/// methods built on it, as in PHP, before the model is saved.
#[derive(Debug, Clone, Event)]
pub struct TranslationHasBeenSet<M> {
    /// The model, with the new translation set.
    pub model: M,
    /// The translatable attribute, such as `name`.
    pub key: String,
    /// The locale of the translation.
    pub locale: String,
    /// The previous translation, or `""` when there was none, as in PHP.
    pub old_value: Value,
    /// The new translation.
    pub new_value: Value,
}
