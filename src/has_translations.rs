//! `HasTranslations`: the PHP package's trait of the same name.

use std::future::Future;

use indexmap::IndexMap;
use serde_json::Value;

use crate::config::{self, MissingTranslation, TranslatableConfig};
use crate::error::AttributeIsNotTranslatable;
use crate::events::TranslationHasBeenSet;
use crate::translations::TranslationsField;

/// The translations of every translatable attribute, by attribute and then by locale.
pub type AllTranslations = IndexMap<String, IndexMap<String, Value>>;

/// A model with translatable attributes: the PHP package's `HasTranslations` trait.
///
/// Implement it with the [`translatable!`](crate::translatable) macro, which lists the
/// translatable fields as PHP's `$translatable` property does:
///
/// ```ignore
/// use laravel_translatable::{HasTranslations, Translations, translatable};
///
/// #[model]
/// pub struct NewsItem {
///     pub id: i64,
///     pub name: Translations,
/// }
///
/// translatable!(NewsItem { name });
///
/// news_item.set_translation("name", "nl", "Naam in het Nederlands").await?;
/// news_item.get_translation("name", "nl", true)?;   // "Naam in het Nederlands"
/// news_item.translated("name")?;                    // in the current locale
/// ```
///
/// The methods that change translations only change the model in memory, as in PHP; save it
/// with `update!` or `save` afterwards.
pub trait HasTranslations: Sized {
    /// The translatable attributes: `$translatable`.
    fn translatable_attributes() -> &'static [&'static str];

    /// The field of a translatable attribute. The macro implements it.
    #[doc(hidden)]
    fn translations_field(&self, key: &str) -> Option<&dyn TranslationsField>;

    /// The field of a translatable attribute, mutably. The macro implements it.
    #[doc(hidden)]
    fn translations_field_mut(&mut self, key: &str) -> Option<&mut dyn TranslationsField>;

    /// Whether to fall back to another locale when a translation is missing:
    /// `$useFallbackLocale`. `true` by default; override it to turn fallback off for the model.
    fn use_fallback_locale(&self) -> bool {
        true
    }

    /// The model's own fallback locale, as PHP's `getFallbackLocale()` method. `None` uses
    /// the configured one.
    fn fallback_locale(&self) -> Option<String> {
        None
    }

    /// The translatable attributes: `getTranslatableAttributes`.
    fn get_translatable_attributes(&self) -> Vec<String> {
        Self::translatable_attributes()
            .iter()
            .map(|key| (*key).to_owned())
            .collect()
    }

    /// Whether `key` is a translatable attribute: `isTranslatableAttribute`.
    fn is_translatable_attribute(&self, key: &str) -> bool {
        Self::translatable_attributes().contains(&key)
    }

    /// The attribute in the current locale, with fallback, as reading `$model->name` in PHP.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn translated(&self, key: &str) -> Result<Value, AttributeIsNotTranslatable> {
        self.get_translation(key, &config::locale(), self.use_fallback_locale())
    }

    /// The translation for `locale`: `translate`, the same as
    /// [`get_translation`](Self::get_translation).
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn translate(
        &self,
        key: &str,
        locale: &str,
        use_fallback_locale: bool,
    ) -> Result<Value, AttributeIsNotTranslatable> {
        self.get_translation(key, locale, use_fallback_locale)
    }

    /// The translation for `locale`: `getTranslation`.
    ///
    /// With `use_fallback_locale`, a missing translation falls back to the model's
    /// [`fallback_locale`](Self::fallback_locale), then the configured fallback locale, then,
    /// with `fallback_any`, the first translated locale. A translation that is still missing is
    /// `""`, or `null` with `allow_null_for_translation`, and `null` when the column is `NULL`.
    /// The missing-key callback may replace it.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn get_translation(
        &self,
        key: &str,
        locale: &str,
        use_fallback_locale: bool,
    ) -> Result<Value, AttributeIsNotTranslatable> {
        let config = config::current();
        let normalized = self.normalize_locale(key, locale, use_fallback_locale, &config)?;
        let is_key_missing_from_locale = locale != normalized;
        let mut translations = self.get_translations(key, None)?;

        let is_null = self
            .translations_field(key)
            .and_then(TranslationsField::translations)
            .is_none();
        let mut translation = if is_null {
            Value::Null
        } else {
            match translations.shift_remove(&normalized) {
                Some(value) if !value.is_null() => value,
                _ if config.allow_null_for_translation => Value::Null,
                _ => Value::String(String::new()),
            }
        };

        if is_key_missing_from_locale && let Some(callback) = &config.missing_key_callback {
            let missing = MissingTranslation {
                model: std::any::type_name::<Self>(),
                key: key.to_owned(),
                locale: locale.to_owned(),
                translation: translation.clone(),
                fallback_locale: normalized.clone(),
            };
            if let Some(replacement) = callback.call(&missing) {
                translation = Value::String(replacement);
            }
        }

        Ok(translation)
    }

    /// The translation for `locale`, with fallback: `getTranslationWithFallback`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn get_translation_with_fallback(&self, key: &str, locale: &str) -> Result<Value, AttributeIsNotTranslatable> {
        self.get_translation(key, locale, true)
    }

    /// The translation for `locale`, without fallback: `getTranslationWithoutFallback`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn get_translation_without_fallback(&self, key: &str, locale: &str) -> Result<Value, AttributeIsNotTranslatable> {
        self.get_translation(key, locale, false)
    }

    /// The attribute's translations, by locale: `getTranslations($key, $allowedLocales)`.
    ///
    /// `null` and `""` translations are left out unless `allow_null_for_translation` and
    /// `allow_empty_string_for_translation` keep them. With `allowed_locales`, only those
    /// locales are returned.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn get_translations(
        &self,
        key: &str,
        allowed_locales: Option<&[&str]>,
    ) -> Result<IndexMap<String, Value>, AttributeIsNotTranslatable> {
        let field = self.guard(key)?;
        let config = config::current();

        Ok(field
            .translations()
            .map(|translations| {
                translations
                    .as_map()
                    .iter()
                    .filter(|(locale, value)| filter_translation(value, locale, allowed_locales, &config))
                    .map(|(locale, value)| (locale.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The translations of every translatable attribute: `getTranslations()` without a key, and
    /// the `translations` attribute.
    fn all_translations(&self, allowed_locales: Option<&[&str]>) -> AllTranslations {
        Self::translatable_attributes()
            .iter()
            .map(|key| {
                let translations = self.get_translations(key, allowed_locales).unwrap_or_default();
                ((*key).to_owned(), translations)
            })
            .collect()
    }

    /// Sets the translation for `locale` and dispatches [`TranslationHasBeenSet`]:
    /// `setTranslation`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable, or with a
    /// listener's error.
    fn set_translation(
        &mut self,
        key: &str,
        locale: &str,
        value: impl Into<Value>,
    ) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let event = self.put_translation(key, locale, value.into());

        async move {
            dispatch(event?).await?;
            Ok(self)
        }
    }

    /// Sets several translations, one [`set_translation`](Self::set_translation) per locale:
    /// `setTranslations`. An empty map sets the attribute to `{}`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable, or with a
    /// listener's error.
    fn set_translations<K: Into<String>, V: Into<Value>>(
        &mut self,
        key: &str,
        translations: impl IntoIterator<Item = (K, V)>,
    ) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let translations: Vec<(String, Value)> = translations
            .into_iter()
            .map(|(locale, value)| (locale.into(), value.into()))
            .collect();
        let events = self.put_translations(key, translations);

        async move {
            for event in events? {
                dispatch(event).await?;
            }
            Ok(self)
        }
    }

    /// Removes the translation for `locale`: `forgetTranslation`. As in PHP, the remaining
    /// translations are set again, which dispatches [`TranslationHasBeenSet`] for each.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable, or with a
    /// listener's error.
    fn forget_translation(&mut self, key: &str, locale: &str) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let events = self.remove_translation(key, locale);

        async move {
            for event in events? {
                dispatch(event).await?;
            }
            Ok(self)
        }
    }

    /// Removes every translation of the attribute: `forgetTranslations`. With `as_null`, the
    /// column becomes `NULL` (or `{}` for a field that isn't an `Option`).
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable, or with a
    /// listener's error.
    fn forget_translations(
        &mut self,
        key: &str,
        as_null: bool,
    ) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let result = (|| {
            let mut events = Vec::new();
            for locale in self.get_translated_locales(key)? {
                events.extend(self.remove_translation(key, &locale)?);
            }
            if as_null && let Some(field) = self.translations_field_mut(key) {
                field.set_null();
            }
            Ok::<_, AttributeIsNotTranslatable>(events)
        })();

        async move {
            for event in result? {
                dispatch(event).await?;
            }
            Ok(self)
        }
    }

    /// Removes the translation for `locale` from every translatable attribute:
    /// `forgetAllTranslations`.
    ///
    /// # Errors
    ///
    /// Fails with a listener's error.
    fn forget_all_translations(&mut self, locale: &str) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let mut events = Vec::new();
        for key in Self::translatable_attributes() {
            if let Ok(removed) = self.remove_translation(key, locale) {
                events.extend(removed);
            }
        }

        async move {
            for event in events {
                dispatch(event).await?;
            }
            Ok(self)
        }
    }

    /// The locales the attribute has translations for: `getTranslatedLocales`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn get_translated_locales(&self, key: &str) -> Result<Vec<String>, AttributeIsNotTranslatable> {
        Ok(self.get_translations(key, None)?.into_keys().collect())
    }

    /// Whether the attribute has a translation for `locale`, or the current locale when `None`:
    /// `hasTranslation`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable.
    fn has_translation(&self, key: &str, locale: Option<&str>) -> Result<bool, AttributeIsNotTranslatable> {
        let locale = locale.map_or_else(config::locale, str::to_owned);
        Ok(self.get_translations(key, None)?.contains_key(&locale))
    }

    /// Replaces every translation of the attribute: `replaceTranslations`.
    ///
    /// # Errors
    ///
    /// Fails with [`AttributeIsNotTranslatable`] when `key` isn't translatable, or with a
    /// listener's error.
    fn replace_translations<K: Into<String>, V: Into<Value>>(
        &mut self,
        key: &str,
        translations: impl IntoIterator<Item = (K, V)>,
    ) -> impl Future<Output = laravel::Result<&mut Self>> + Send
    where
        Self: Clone + Send + Sync + 'static,
    {
        let translations: Vec<(String, Value)> = translations
            .into_iter()
            .map(|(locale, value)| (locale.into(), value.into()))
            .collect();
        let result = (|| {
            let mut events = Vec::new();
            for locale in self.get_translated_locales(key)? {
                events.extend(self.remove_translation(key, &locale)?);
            }
            events.extend(self.put_translations(key, translations)?);
            Ok::<_, AttributeIsNotTranslatable>(events)
        })();

        async move {
            for event in result? {
                dispatch(event).await?;
            }
            Ok(self)
        }
    }

    /// Writes the translatable columns to the database, as `$model->save()` after
    /// `setTranslation` in PHP.
    ///
    /// `update!` writes only the fields whose values it is given and that differ from the
    /// model's, so after changing translations in memory, save them with this method:
    ///
    /// ```ignore
    /// news_item.set_translation("name", "nl", "Naam").await?;
    /// news_item.save_translations().await?;
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when the database query fails.
    fn save_translations(&self) -> impl Future<Output = laravel::Result<()>> + Send
    where
        Self: laravel::model::Model,
    {
        let mut values = laravel::db::Values::new();
        for key in Self::translatable_attributes() {
            let json = self
                .translations_field(key)
                .and_then(TranslationsField::translations)
                .map(|translations| serde_json::to_value(translations).unwrap_or_default());
            values = values.set(key, json);
        }

        let id = <Self as laravel::model::Model>::META.key.get(self).clone();
        let query = laravel::model::__query::<Self>().filter(<Self as laravel::model::Model>::META.key.eq(id));

        async move {
            query.update_values(values).await?;
            Ok(())
        }
    }

    /// Every locale any translatable attribute has a translation for: `locales`.
    fn locales(&self) -> Vec<String> {
        let mut locales: Vec<String> = Vec::new();
        for key in Self::translatable_attributes() {
            for locale in self.get_translated_locales(key).unwrap_or_default() {
                if !locales.contains(&locale) {
                    locales.push(locale);
                }
            }
        }
        locales
    }

    #[doc(hidden)]
    fn guard(&self, key: &str) -> Result<&dyn TranslationsField, AttributeIsNotTranslatable> {
        self.translations_field(key)
            .filter(|_| self.is_translatable_attribute(key))
            .ok_or_else(|| not_translatable::<Self>(key))
    }

    #[doc(hidden)]
    fn normalize_locale(
        &self,
        key: &str,
        locale: &str,
        use_fallback_locale: bool,
        config: &TranslatableConfig,
    ) -> Result<String, AttributeIsNotTranslatable> {
        let translated = self.get_translated_locales(key)?;

        if translated.iter().any(|translated| translated == locale) || !use_fallback_locale {
            return Ok(locale.to_owned());
        }

        let fallback = self
            .fallback_locale()
            .or_else(|| config.fallback_locale.clone())
            .unwrap_or_else(|| config.app_fallback_locale.clone());

        if translated.contains(&fallback) {
            return Ok(fallback);
        }

        if config.fallback_any
            && let Some(first) = translated.first()
        {
            return Ok(first.clone());
        }

        Ok(locale.to_owned())
    }

    /// `setTranslation` without dispatching: returns the event to dispatch.
    #[doc(hidden)]
    fn put_translation(
        &mut self,
        key: &str,
        locale: &str,
        value: Value,
    ) -> Result<TranslationHasBeenSet<Self>, AttributeIsNotTranslatable>
    where
        Self: Clone,
    {
        // As PHP, start from the filtered translations, so `null` and `""` ones are dropped.
        let mut translations = self.get_translations(key, None)?;
        let old_value = translations
            .get(locale)
            .cloned()
            .unwrap_or_else(|| Value::String(String::new()));
        translations.insert(locale.to_owned(), value.clone());

        let field = self
            .translations_field_mut(key)
            .ok_or_else(|| not_translatable::<Self>(key))?;
        *field.translations_mut() = translations.into_iter().collect();

        Ok(TranslationHasBeenSet {
            model: self.clone(),
            key: key.to_owned(),
            locale: locale.to_owned(),
            old_value,
            new_value: value,
        })
    }

    #[doc(hidden)]
    fn put_translations(
        &mut self,
        key: &str,
        translations: Vec<(String, Value)>,
    ) -> Result<Vec<TranslationHasBeenSet<Self>>, AttributeIsNotTranslatable>
    where
        Self: Clone,
    {
        self.guard(key)?;

        if translations.is_empty() {
            if let Some(field) = self.translations_field_mut(key) {
                field.translations_mut().clear();
            }
            return Ok(Vec::new());
        }

        translations
            .into_iter()
            .map(|(locale, value)| self.put_translation(key, &locale, value))
            .collect()
    }

    /// `forgetTranslation` without dispatching: PHP unsets the locale and sets the remaining
    /// translations again.
    #[doc(hidden)]
    fn remove_translation(
        &mut self,
        key: &str,
        locale: &str,
    ) -> Result<Vec<TranslationHasBeenSet<Self>>, AttributeIsNotTranslatable>
    where
        Self: Clone,
    {
        let mut remaining = self.get_translations(key, None)?;
        remaining.shift_remove(locale);

        if let Some(field) = self.translations_field_mut(key) {
            field.translations_mut().remove(locale);
        }

        self.put_translations(key, remaining.into_iter().collect())
    }
}

fn not_translatable<M: HasTranslations>(key: &str) -> AttributeIsNotTranslatable {
    AttributeIsNotTranslatable {
        key: key.to_owned(),
        translatable_attributes: M::translatable_attributes()
            .iter()
            .map(|key| (*key).to_owned())
            .collect(),
    }
}

/// `filterTranslations`.
fn filter_translation(value: &Value, locale: &str, allowed: Option<&[&str]>, config: &TranslatableConfig) -> bool {
    if value.is_null() && !config.allow_null_for_translation {
        return false;
    }

    if value.as_str() == Some("") && !config.allow_empty_string_for_translation {
        return false;
    }

    allowed.is_none_or(|allowed| allowed.contains(&locale))
}

/// Dispatches the event inside an application. Outside one, such as in a plain unit test, there
/// are no listeners, so nothing is dispatched.
async fn dispatch<M: Send + Sync + 'static>(event: TranslationHasBeenSet<M>) -> laravel::Result<()> {
    if laravel::context::Context::current().is_none() {
        return Ok(());
    }

    laravel::event::dispatch(event).await
}
