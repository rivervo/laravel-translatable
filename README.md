# Translatable for Laravel Rust

`laravel-translatable` is a port of [spatie/laravel-translatable](https://github.com/spatie/laravel-translatable) to [Laravel Rust](https://crates.io/crates/laravel-rust). It makes model attributes translatable: the translations are stored as JSON in the attribute's own column, with no extra tables.

> [!NOTE]
> This is a community port maintained by [Rivervo](https://github.com/rivervo). It is not an official Spatie package. It follows spatie/laravel-translatable **6.15.0**: the same JSON format (`{"en":"Hello","nl":"Hallo"}`), the same fallback rules, settings, event, query scopes and error message, with Rust naming. A database shared with a PHP application reads and writes the same values. All credit for the design goes to [Spatie](https://spatie.be) and the package's contributors.

- [Installation](#installation)
- [Making a model translatable](#making-a-model-translatable)
- [Getting translations](#getting-translations)
- [Setting and saving translations](#setting-and-saving-translations)
- [Removing translations](#removing-translations)
- [The current locale](#the-current-locale)
- [Fallbacks](#fallbacks)
- [Querying translations](#querying-translations)
- [Events](#events)
- [Serialization](#serialization)
- [Testing](#testing)
- [Differences from PHP](#differences-from-php)
- [Not yet ported (planned for a later release)](#not-yet-ported-planned-for-a-later-release)
- [License](#license)

## Installation

Add the crate to your application:

```shell
cargo add laravel-translatable
```

Register the service provider in `src/app.rs`:

```rust
use laravel_translatable::TranslatableServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(TranslatableServiceProvider::new());
    })
```

The package has no tables of its own. Store each translatable attribute in a `json` column (a `text` column works too):

```rust
tx.schema()
    .create("news_items", |table| {
        table.id();
        table.json("name");
        table.json("summary").nullable();
    })
    .await
```

## Making a model translatable

Give each translatable field the `Translations` type (`Option<Translations>` for a nullable column), and list the fields with `translatable!`, as PHP's `$translatable` property does:

```rust
use laravel::model::model;
use laravel_translatable::{HasTranslations, Translations, translatable};

#[model]
pub struct NewsItem {
    pub id: i64,
    pub name: Translations,
    pub summary: Option<Translations>,
}

translatable!(NewsItem { name, summary });
```

The macro implements `HasTranslations`, which carries every method of PHP's trait. To turn fallback off for one model (PHP's `$useFallbackLocale = false`) or give it its own fallback locale (PHP's `getFallbackLocale()`), implement the trait yourself and override `use_fallback_locale` or `fallback_locale`.

## Getting translations

```rust
news_item.translated("name")?;                        // the current locale, with fallback ($newsItem->name)
news_item.get_translation("name", "nl", true)?;       // with fallback
news_item.get_translation("name", "nl", false)?;      // without fallback
news_item.get_translation_with_fallback("name", "nl")?;
news_item.get_translation_without_fallback("name", "nl")?;

news_item.get_translations("name", None)?;            // {"en": "...", "nl": "..."}
news_item.get_translations("name", Some(&["en"]))?;   // only these locales
news_item.all_translations(None);                     // every attribute: getTranslations()
news_item.get_translated_locales("name")?;            // ["en", "nl"]
news_item.has_translation("name", Some("nl"))?;
news_item.locales();                                  // every locale of every attribute
news_item.is_translatable_attribute("name");
```

Translations are `serde_json::Value`s, usually strings. A missing translation is `""`, or `null` when the column is `NULL`, as in PHP. Asking for an attribute that isn't translatable fails with `AttributeIsNotTranslatable`: "Cannot translate attribute \`title\` as it's not one of the translatable attributes: \`name, summary\`".

## Setting and saving translations

```rust
news_item.set_translation("name", "nl", "Naam in het Nederlands").await?;
news_item.set_translations("name", [("en", "Name in English"), ("nl", "Naam in het Nederlands")]).await?;
news_item.replace_translations("name", [("fr", "Nom en français")]).await?;

news_item.save_translations().await?;
```

As in PHP, these methods change the model in memory and dispatch the `TranslationHasBeenSet` event, which is why they are `async`. Save the translatable columns with `save_translations`, PHP's `$newsItem->save()`. (The framework's `update!` writes only values that differ from the model's, so it doesn't see translations already set in memory.)

To create a model with translations, pass them to `create!`:

```rust
let name = Translations::from([("en", "Name in English"), ("nl", "Naam in het Nederlands")]);
let news_item = create!(NewsItem { name }).await?;
```

## Removing translations

```rust
news_item.forget_translation("name", "nl").await?;    // one locale of one attribute
news_item.forget_translations("name", false).await?;  // every locale of the attribute, stored as []
news_item.forget_translations("summary", true).await?; // and make the column NULL
news_item.forget_all_translations("nl").await?;       // one locale of every attribute
```

## The current locale

The current locale is `APP_LOCALE`, as Laravel's `app.locale`, `en` by default. Change it for the rest of a request, job or command with `set_locale`, as `App::setLocale()`. A middleware is a good place:

```rust
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    let locale = request.header("accept-language").unwrap_or("en");
    laravel_translatable::set_locale(&locale[..locale.len().min(2)]);

    next.run(request).await
}
```

`laravel_translatable::locale()` returns the current locale. Laravel Rust 0.3 has no application locale of its own, so this package keeps it.

## Fallbacks

When a translation is missing, `get_translation` with fallback tries, in PHP's order:

1. the model's own `fallback_locale()`;
2. the configured `fallback_locale`;
3. `APP_FALLBACK_LOCALE`, as Laravel's `app.fallback_locale`, `en` by default;
4. with `fallback_any`, the first locale that has a translation.

Configure them on the provider with the methods of PHP's `Translatable` class:

```rust
use laravel_translatable::TranslatableServiceProvider;

TranslatableServiceProvider::new()
    .fallback(Some("en"), true, Some(|missing: &MissingTranslation| {
        tracing::warn!("missing {} translation for {}", missing.locale, missing.key);
        None // keep the fallback; Some(text) replaces it
    }))
    .allow_null_for_translation(false)
    .allow_empty_string_for_translation(false)
    .locales(["en", "nl"])
```

| Setting | Default | PHP |
|---|---|---|
| `fallback_locale` | `None` (use `APP_FALLBACK_LOCALE`) | `$fallbackLocale` |
| `fallback_any` | `false` | `$fallbackAny` |
| `missing_key_callback` | `None` | `$missingKeyCallback` |
| `allow_null_for_translation` | `false` | `$allowNullForTranslation` |
| `allow_empty_string_for_translation` | `false` | `$allowEmptyStringForTranslation` |
| `locales` | empty (the current locale) | `$locales`, for `where_translation_like` |

The same fields live on the `TranslatableConfig` section, if you prefer `with_config`.

## Querying translations

The PHP scopes are conditions for `filter`, on JSON paths, so they work on SQLite, PostgreSQL, MySQL and MariaDB:

```rust
use laravel_translatable::{where_json_contains_locale, where_json_contains_locales, where_locale, where_locales, where_translation_like};

NewsItem::query().filter(where_locale("name", "en")).get().await?;
NewsItem::query().filter(where_locales("name", &["en", "nl"])).get().await?;
NewsItem::query().filter(where_json_contains_locale("name", "en", "Hello", "=")).get().await?;
NewsItem::query().filter(where_json_contains_locales("name", &["en", "nl"], "Hello", "=")).get().await?;
NewsItem::query().filter(where_translation_like(&["name", "summary"], "hello", None)).get().await?;
```

`where_translation_like` ignores case and, as in PHP, treats `%` and `_` in the search as wildcards. The column and locale become a JSON path, so pass names your code chooses, never raw request input.

## Events

`set_translation` and the methods built on it dispatch `TranslationHasBeenSet<M>`, PHP's `TranslationHasBeenSetEvent`, with the model, key, locale, old value and new value:

```rust
use laravel_translatable::events::TranslationHasBeenSet;

#[listener]
pub async fn log_translation(event: Event<TranslationHasBeenSet<NewsItem>>) -> laravel::Result<()> {
    tracing::info!("{} [{}] set to {}", event.key, event.locale, event.new_value);
    Ok(())
}
```

## Serialization

A translatable field serializes to all of its translations, as PHP's `toArray()` does: `"name": {"en": "Hello", "nl": "Hallo"}`.

## Testing

The package's tests port the PHP test suite where it maps, against SQLite, including JSON written exactly as PHP writes it and JSON written by PHP being read back:

```shell
cargo test --all-features
```

## Differences from PHP

- **Translations are read with methods**, such as `translated("name")` for `$model->name`, because a Rust field can't change what it returns by locale.
- **Changing translations is `async`**, because it dispatches `TranslationHasBeenSet` as PHP does, and **`save_translations()` saves them**, as described above.
- **The missing-key callback gets the model's type name** in `MissingTranslation::model`, not the model itself, and returns `Option<String>`; there's no exception to catch.
- **The current locale is the package's own** (`set_locale`, `locale`), read from `APP_LOCALE`, since Laravel Rust 0.3 has no application locale.

## Not yet ported (planned for a later release)

- **Nested JSON keys** (`$model->setTranslation('nested->field', ...)`).
- **Mutators and accessors on translated attributes**, which Laravel Rust models don't have.
- **`usingLocale` / `setLocale` on a model instance**; use `set_locale` or pass the locale explicitly.
- **The `#[Translatable]` attribute** as an alternative to listing the fields; use `translatable!`.

## License

Translatable for Laravel Rust is open-sourced software licensed under the [MIT license](LICENSE.md). spatie/laravel-translatable is © Spatie.
