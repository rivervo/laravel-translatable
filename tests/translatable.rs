//! A port of the PHP package's `tests/TranslatableTest.php` and `tests/EventTest.php`, where they
//! map. Mutators, accessors and nested keys aren't ported (see the README).

mod common;

use common::{TestModel, TestModelWithoutFallback, configure_with, model};
use laravel::db;
use laravel::event;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_translatable::events::TranslationHasBeenSet;
use laravel_translatable::{
    HasTranslations, TranslatableServiceProvider, Translations, set_locale, where_json_contains_locale,
    where_json_contains_locales, where_locale, where_locales, where_translation_like,
};
use serde_json::{Value, json};

fn s(text: &str) -> Value {
    Value::String(text.to_owned())
}

fn with_fallback_nl_package_en() -> Application {
    configure_with(
        TranslatableServiceProvider::new().fallback::<fn(&_) -> _>(Some("en"), false, None),
        |config| {
            config.app_fallback_locale = "nl".to_owned();
        },
    )
    .create()
}

#[laravel::test(app = with_fallback_nl_package_en)]
async fn it_will_return_package_fallback_locale_translation_when_getting_an_unknown_locale(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "fr", true)?, s("testValue_en"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_return_default_fallback_locale_translation_when_getting_an_unknown_locale(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "fr", true)?, s("testValue_en"));
    assert_eq!(model.get_translation_with_fallback("name", "fr")?, s("testValue_en"));
    assert_eq!(model.get_translation("name", "fr", false)?, s(""));
    assert_eq!(model.get_translation_without_fallback("name", "fr")?, s(""));
    Ok(())
}

fn with_missing_key_callback() -> Application {
    configure_with(
        TranslatableServiceProvider::new().fallback(
            None,
            false,
            Some(|missing: &laravel_translatable::MissingTranslation| {
                (missing.key == "name" && missing.locale == "fr").then(|| "from callback".to_owned())
            }),
        ),
        |_| {},
    )
    .create()
}

#[laravel::test(app = with_missing_key_callback)]
async fn it_will_use_callback_fallback_return_value_as_translation(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "fr", true)?, s("from callback"));
    // Not run for an existing translation, and `None` keeps the translation.
    assert_eq!(model.get_translation("name", "en", true)?, s("testValue_en"));
    assert_eq!(model.get_translation("name", "de", true)?, s("testValue_en"));
    Ok(())
}

fn with_empty_fallback() -> Application {
    configure_with(
        TranslatableServiceProvider::new().fallback::<fn(&_) -> _>(Some(""), false, None),
        |config| {
            config.app_fallback_locale = String::new();
        },
    )
    .create()
}

#[laravel::test(app = with_empty_fallback)]
async fn it_will_return_an_empty_string_when_getting_an_unknown_locale_and_fallback_is_empty(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "fr", true)?, s(""));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_save_a_translated_attribute(_app: Application) -> laravel::Result<()> {
    let mut model = create!(TestModel {}).await?;
    model.set_translation("name", "en", "testValue_en").await?;
    model.save_translations().await?;

    let fresh = TestModel::find(model.id).await?.expect("the model");
    assert_eq!(fresh.translated("name")?, s("testValue_en"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_set_translated_values_when_creating_a_model(_app: Application) -> laravel::Result<()> {
    let name = Some(Translations::from([("en", "testValue_en")]));
    let model = create!(TestModel { name }).await?;

    assert_eq!(model.translated("name")?, s("testValue_en"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_stores_translations_as_the_php_package_does(_app: Application) -> laravel::Result<()> {
    let mut model = create!(TestModel {}).await?;
    model.set_translation("name", "en", "Hello / \"world\"").await?;
    model.set_translation("name", "nl", "Hallo wêreld").await?;
    model.save_translations().await?;

    let raw: Option<String> = db::table("test_models").value("name").await?;
    // `JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES`, locales in the order they were set.
    assert_eq!(
        raw.as_deref(),
        Some(r#"{"en":"Hello / \"world\"","nl":"Hallo wêreld"}"#)
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_reads_translations_written_by_php(_app: Application) -> laravel::Result<()> {
    db::table("test_models")
        .insert(db::values! { name: r#"{"en":"Hello","nl":"Hallo"}"#, other_field: "[]" })
        .await?;

    let model = TestModel::query().first().await?.expect("the model");
    assert_eq!(model.get_translation("name", "nl", true)?, s("Hallo"));
    assert!(model.get_translations("other_field", None)?.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_return_the_value_of_the_current_locale_when_using_the_property(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;

    set_locale("fr");

    assert_eq!(model.translated("name")?, s("testValue_fr"));
    assert_eq!(laravel_translatable::locale(), "fr");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_get_all_translations_in_one_go(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;
    model.set_translation("other_field", "en", "testValue_en").await?;
    model.set_translation("other_field", "fr", "testValue_fr").await?;

    assert_eq!(
        json!(model.get_translations("name", None)?),
        json!({ "en": "testValue_en", "fr": "testValue_fr" })
    );
    assert_eq!(
        json!(model.get_translations("name", Some(&["en"]))?),
        json!({ "en": "testValue_en" })
    );
    assert_eq!(
        json!(model.all_translations(None)),
        json!({
            "name": { "en": "testValue_en", "fr": "testValue_fr" },
            "other_field": { "en": "testValue_en", "fr": "testValue_fr" },
        })
    );
    assert_eq!(
        json!(model.all_translations(Some(&["en"]))),
        json!({ "name": { "en": "testValue_en" }, "other_field": { "en": "testValue_en" } })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_get_the_locales_which_have_a_translation(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;
    model.set_translation("other_field", "de", "testValue_de").await?;

    assert_eq!(model.get_translated_locales("name")?, ["en", "fr"]);
    assert_eq!(model.locales(), ["en", "fr", "de"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_forget_a_translation(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;

    model.forget_translation("name", "en").await?;

    assert_eq!(
        json!(model.get_translations("name", None)?),
        json!({ "fr": "testValue_fr" })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_forget_all_translations_of_field(_app: Application) -> laravel::Result<()> {
    let mut model = create!(TestModel {}).await?;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;

    model.forget_translations("name", false).await?;
    assert!(model.get_translations("name", None)?.is_empty());

    model.save_translations().await?;
    let raw: Option<String> = db::table("test_models").value("name").await?;
    assert_eq!(raw.as_deref(), Some("[]"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_forget_all_translations_of_field_and_make_field_null(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    model.forget_translations("name", true).await?;

    assert!(model.name.is_none());
    assert_eq!(model.get_translation("name", "en", true)?, Value::Null);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_forget_all_translations(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "fr", "testValue_fr").await?;
    model.set_translation("other_field", "en", "testValue_en").await?;
    model.set_translation("other_field", "fr", "testValue_fr").await?;

    model.forget_all_translations("en").await?;

    assert_eq!(
        json!(model.get_translations("name", None)?),
        json!({ "fr": "testValue_fr" })
    );
    assert_eq!(
        json!(model.get_translations("other_field", None)?),
        json!({ "fr": "testValue_fr" })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_throw_an_exception_when_trying_to_translate_an_untranslatable_attribute(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;

    let error = model.set_translation("untranslated", "en", "value").await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "Cannot translate attribute `untranslated` as it's not one of the translatable attributes: `name, other_field`"
    );
    assert!(model.get_translation("untranslated", "en", true).is_err());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_set_multiple_translations_at_once(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model
        .set_translations("name", [("en", "hello"), ("fr", "bonjour"), ("de", "hallo")])
        .await?;

    assert_eq!(
        json!(model.get_translations("name", None)?),
        json!({ "en": "hello", "fr": "bonjour", "de": "hallo" })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_check_if_an_attribute_is_translatable_and_has_translation(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    assert!(model.is_translatable_attribute("name"));
    assert!(!model.is_translatable_attribute("untranslated"));

    model.set_translation("name", "en", "testValue_en").await?;
    assert!(model.has_translation("name", None)?);
    assert!(model.has_translation("name", Some("en"))?);
    assert!(!model.has_translation("name", Some("fr"))?);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_handles_null_values_from_the_database(_app: Application) -> laravel::Result<()> {
    let model = create!(TestModel {}).await?;
    let fresh = TestModel::find(model.id).await?.expect("the model");

    assert_eq!(fresh.translated("name")?, Value::Null);
    assert!(fresh.get_translations("name", None)?.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_return_fallback_locale_translation_when_getting_an_empty_translation_from_the_locale(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;
    model.set_translation("name", "nl", "").await?;

    assert_eq!(model.get_translation("name", "nl", true)?, s("testValue_en"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_return_correct_translation_value_if_value_is_set_to_zero(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "nl", "0").await?;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "nl", true)?, s("0"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_replace_translations(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model
        .set_translations("name", [("en", "testValue_en"), ("nl", "testValue_nl")])
        .await?;

    model
        .replace_translations("name", [("de", "testValue_de"), ("fr", "testValue_fr")])
        .await?;

    assert_eq!(
        json!(model.get_translations("name", None)?),
        json!({ "de": "testValue_de", "fr": "testValue_fr" })
    );
    Ok(())
}

fn with_fallback_any() -> Application {
    configure_with(
        TranslatableServiceProvider::new().fallback::<fn(&_) -> _>(None, true, None),
        |config| {
            config.app_fallback_locale = "en".to_owned();
        },
    )
    .create()
}

#[laravel::test(app = with_fallback_any)]
async fn it_can_use_any_locale_if_given_locale_not_set(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "fr", "testValue_fr").await?;
    model.set_translation("name", "de", "testValue_de").await?;

    assert_eq!(model.get_translation("name", "nl", true)?, s("testValue_fr"));
    assert_eq!(model.get_translation("name", "de", true)?, s("testValue_de"));
    assert_eq!(model.get_translation("name", "nl", false)?, s(""));
    Ok(())
}

#[laravel::test(app = with_fallback_any)]
async fn it_will_return_fallback_translation_when_fallback_any_set(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "fr", "testValue_fr").await?;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(model.get_translation("name", "nl", true)?, s("testValue_en"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_disable_attribute_locale_fallback_on_a_per_model_basis(_app: Application) -> laravel::Result<()> {
    let mut model = create!(TestModelWithoutFallback {}).await?;
    model.set_translation("name", "en", "testValue_en").await?;

    set_locale("fr");

    assert_eq!(model.translated("name")?, s(""));
    Ok(())
}

fn allowing_empty_and_null() -> Application {
    configure_with(
        TranslatableServiceProvider::new()
            .allow_empty_string_for_translation(true)
            .allow_null_for_translation(true),
        |_| {},
    )
    .create()
}

#[laravel::test(app = allowing_empty_and_null)]
async fn it_should_return_locales_with_empty_and_null_translations_when_allowed(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model
        .set_translations("name", [("en", s("testValue_en")), ("fr", s("")), ("de", Value::Null)])
        .await?;

    assert_eq!(model.get_translated_locales("name")?, ["en", "fr", "de"]);
    assert_eq!(model.get_translation("name", "de", false)?, Value::Null);
    assert_eq!(model.get_translation("name", "nl", false)?, Value::Null);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_not_return_locales_with_empty_or_null_translations_by_default(
    _app: Application,
) -> laravel::Result<()> {
    let mut model = model().await;
    model
        .set_translations("name", [("en", s("testValue_en")), ("fr", s("")), ("de", Value::Null)])
        .await?;

    assert_eq!(model.get_translated_locales("name")?, ["en"]);
    assert_eq!(model.get_translation("name", "de", false)?, s(""));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_set_an_array_list_as_value_for_translation(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", json!(["foo", "bar"])).await?;

    assert_eq!(model.get_translation("name", "en", true)?, json!(["foo", "bar"]));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_treat_an_empty_array_as_value_for_clearing_translations(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    model.set_translations("name", Vec::<(String, Value)>::new()).await?;

    assert!(model.get_translations("name", None)?.is_empty());
    Ok(())
}

async fn seed_query_models() -> laravel::Result<()> {
    for name in [
        json!({ "en": "testValue_en", "nl": "testValue_nl" }),
        json!({ "en": "testValue_en2", "fr": "testValue_fr" }),
        json!({ "de": "Hallo Welt" }),
    ] {
        db::table("test_models")
            .insert(db::values! { name: name.to_string() })
            .await?;
    }
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_queries_the_database_whether_a_locale_exists(_app: Application) -> laravel::Result<()> {
    seed_query_models().await?;

    assert_eq!(TestModel::query().filter(where_locale("name", "en")).count().await?, 2);
    assert_eq!(TestModel::query().filter(where_locale("name", "nl")).count().await?, 1);
    assert_eq!(
        TestModel::query()
            .filter(where_locales("name", &["nl", "fr"]))
            .count()
            .await?,
        2
    );
    assert_eq!(TestModel::query().filter(where_locales("name", &[])).count().await?, 0);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_queries_the_database_whether_a_value_exists_in_a_locale(_app: Application) -> laravel::Result<()> {
    seed_query_models().await?;

    assert_eq!(
        TestModel::query()
            .filter(where_json_contains_locale("name", "en", "testValue_en", "="))
            .count()
            .await?,
        1
    );
    assert_eq!(
        TestModel::query()
            .filter(where_json_contains_locale("name", "en", "testValue_en", "!="))
            .count()
            .await?,
        1
    );
    assert_eq!(
        TestModel::query()
            .filter(where_json_contains_locales("name", &["nl", "fr"], "testValue_fr", "="))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_search_translations_case_insensitively_across_columns_and_locales(
    _app: Application,
) -> laravel::Result<()> {
    seed_query_models().await?;

    assert_eq!(
        TestModel::query()
            .filter(where_translation_like(&["name"], "VALUE_EN", Some(&["en"])))
            .count()
            .await?,
        2
    );
    assert_eq!(
        TestModel::query()
            .filter(where_translation_like(&["name"], "welt", Some(&["en", "de"])))
            .count()
            .await?,
        1
    );
    // The current locale when none are passed or configured.
    assert_eq!(
        TestModel::query()
            .filter(where_translation_like(&["name"], "welt", None))
            .count()
            .await?,
        0
    );
    // No columns or no locales match nothing.
    assert_eq!(
        TestModel::query()
            .filter(where_translation_like(&[], "value", None))
            .count()
            .await?,
        0
    );
    assert_eq!(
        TestModel::query()
            .filter(where_translation_like(&["name"], "value", Some(&[])))
            .count()
            .await?,
        0
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_serializes_all_translations_as_php_to_array_does(_app: Application) -> laravel::Result<()> {
    let mut model = model().await;
    model.set_translation("name", "en", "testValue_en").await?;

    assert_eq!(serde_json::to_value(&model)?["name"], json!({ "en": "testValue_en" }));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_fire_an_event_when_a_translation_has_been_set(_app: Application) -> laravel::Result<()> {
    let events = event::fake();
    let mut model = model().await;

    model.set_translation("name", "en", "testValue_en").await?;

    events.assert_dispatched_where::<TranslationHasBeenSet<TestModel>>(|event| {
        event.key == "name" && event.locale == "en" && event.old_value == s("") && event.new_value == s("testValue_en")
    });
    Ok(())
}
