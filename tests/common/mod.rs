#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::model::model;
use laravel::prelude::*;
use laravel_translatable::{TranslatableConfig, TranslatableServiceProvider, Translations, translatable};

/// The PHP package's `TestModel`, without the mutator field.
#[model]
pub struct TestModel {
    pub id: i64,
    pub name: Option<Translations>,
    pub other_field: Option<Translations>,
}

translatable!(TestModel { name, other_field });

/// `TestModelWithoutFallback`: `$useFallbackLocale = false`.
#[model(table = "test_models")]
pub struct TestModelWithoutFallback {
    pub id: i64,
    pub name: Option<Translations>,
    pub other_field: Option<Translations>,
}

impl laravel_translatable::HasTranslations for TestModelWithoutFallback {
    fn translatable_attributes() -> &'static [&'static str] {
        &["name", "other_field"]
    }

    fn translations_field(&self, key: &str) -> Option<&dyn laravel_translatable::TranslationsField> {
        match key {
            "name" => Some(&self.name),
            "other_field" => Some(&self.other_field),
            _ => None,
        }
    }

    fn translations_field_mut(&mut self, key: &str) -> Option<&mut dyn laravel_translatable::TranslationsField> {
        match key {
            "name" => Some(&mut self.name),
            "other_field" => Some(&mut self.other_field),
            _ => None,
        }
    }

    fn use_fallback_locale(&self) -> bool {
        false
    }

    fn fallback_locale(&self) -> Option<String> {
        None
    }
}

laravel::db::migrations!(fn migrations = "tests/database/migrations");

pub fn configure_with(
    provider: TranslatableServiceProvider,
    config: impl Fn(&mut TranslatableConfig) + Send + Sync + 'static,
) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", "sqlite::memory:"),
            ("APP_LOCALE", "en"),
            ("APP_FALLBACK_LOCALE", "en"),
        ])
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_config(move |settings, _| config(settings.section_mut::<TranslatableConfig>()))
        .with_migrations(migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure_with(TranslatableServiceProvider::new(), |_| {}).create()
}

/// A new, saved test model without translations.
pub async fn model() -> TestModel {
    laravel::model::create!(TestModel {}).await.expect("a test model")
}
