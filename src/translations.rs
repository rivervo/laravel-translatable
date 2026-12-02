//! The value of a translatable column.

use std::fmt;

use indexmap::IndexMap;
use laravel::db;
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// The translations of one attribute, by locale, stored as a JSON object exactly as the PHP
/// package stores it: `{"en":"Hello","nl":"Hallo"}`.
///
/// Declare a translatable field with this type, backed by a `json` (or `text`) column. Use
/// `Option<Translations>` for a nullable column:
///
/// ```ignore
/// #[model]
/// pub struct NewsItem {
///     pub id: i64,
///     pub name: Translations,
///     pub summary: Option<Translations>,
/// }
/// ```
///
/// Locales keep the order they were set in, as in PHP, so a database shared with a PHP
/// application reads and writes the same JSON. Values are usually strings, but any JSON value is
/// kept as it is. No translations are stored as `[]`, as PHP's `json_encode([])` writes them, and
/// both `[]` and `{}` are read.
#[derive(Debug, Clone, Default, PartialEq, db::Json)]
pub struct Translations(IndexMap<String, Value>);

impl Serialize for Translations {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.is_empty() {
            return serializer.collect_seq(std::iter::empty::<Value>());
        }
        serializer.collect_map(&self.0)
    }
}

impl<'de> Deserialize<'de> for Translations {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TranslationsVisitor;

        impl<'de> Visitor<'de> for TranslationsVisitor {
            type Value = Translations;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object of translations")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Translations, A::Error> {
                let mut translations = IndexMap::new();
                while let Some((locale, value)) = map.next_entry::<String, Value>()? {
                    translations.insert(locale, value);
                }
                Ok(Translations(translations))
            }

            // A PHP list is a JSON array: `[]`, or keys `0`, `1`... for a non-empty one.
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Translations, A::Error> {
                let mut translations = IndexMap::new();
                while let Some(value) = seq.next_element::<Value>()? {
                    translations.insert(translations.len().to_string(), value);
                }
                Ok(Translations(translations))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Translations, E> {
                Ok(Translations::default())
            }
        }

        deserializer.deserialize_any(TranslationsVisitor)
    }
}

impl Translations {
    /// No translations, stored as `[]`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The raw value stored for `locale`, without fallback or filtering.
    #[must_use]
    pub fn raw(&self, locale: &str) -> Option<&Value> {
        self.0.get(locale)
    }

    /// The locales and values as they are stored, including `null` and empty values.
    #[must_use]
    pub fn as_map(&self) -> &IndexMap<String, Value> {
        &self.0
    }

    pub(crate) fn remove(&mut self, locale: &str) -> Option<Value> {
        // `shift_remove` keeps the order of the other locales, as PHP's `unset` does.
        self.0.shift_remove(locale)
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

impl<K: Into<String>, V: Into<Value>> FromIterator<(K, V)> for Translations {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        Self(
            iter.into_iter()
                .map(|(locale, value)| (locale.into(), value.into()))
                .collect(),
        )
    }
}

impl<K: Into<String>, V: Into<Value>, const N: usize> From<[(K, V); N]> for Translations {
    fn from(translations: [(K, V); N]) -> Self {
        translations.into_iter().collect()
    }
}

/// A field that holds translations: [`Translations`], or `Option<Translations>` for a nullable
/// column. The [`translatable!`](crate::translatable) macro uses it, so you don't implement it.
pub trait TranslationsField {
    /// The translations, or `None` when the column is `NULL`.
    fn translations(&self) -> Option<&Translations>;

    /// The translations, starting from `{}` when the column is `NULL`.
    fn translations_mut(&mut self) -> &mut Translations;

    /// Sets the column to `NULL`, or to `{}` when it isn't nullable.
    fn set_null(&mut self);
}

impl TranslationsField for Translations {
    fn translations(&self) -> Option<&Translations> {
        Some(self)
    }

    fn translations_mut(&mut self) -> &mut Translations {
        self
    }

    fn set_null(&mut self) {
        self.clear();
    }
}

impl TranslationsField for Option<Translations> {
    fn translations(&self) -> Option<&Translations> {
        self.as_ref()
    }

    fn translations_mut(&mut self) -> &mut Translations {
        self.get_or_insert_with(Translations::new)
    }

    fn set_null(&mut self) {
        *self = None;
    }
}
