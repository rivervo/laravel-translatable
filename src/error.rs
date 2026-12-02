//! The package's error: `Spatie\Translatable\Exceptions\AttributeIsNotTranslatable`.

/// The attribute isn't one of the model's translatable attributes: `AttributeIsNotTranslatable`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Cannot translate attribute `{key}` as it's not one of the translatable attributes: `{}`", .translatable_attributes.join(", "))]
pub struct AttributeIsNotTranslatable {
    /// The attribute that was asked for.
    pub key: String,
    /// The model's translatable attributes.
    pub translatable_attributes: Vec<String>,
}
