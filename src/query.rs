//! The query scopes of the PHP package's trait: `whereLocale`, `whereLocales`,
//! `whereJsonContainsLocale`, `whereJsonContainsLocales` and `whereTranslationLike`.
//!
//! Each returns a condition for `filter`, on JSON paths, so it works on SQLite, PostgreSQL,
//! MySQL and MariaDB:
//!
//! ```ignore
//! use laravel_translatable::{where_locale, where_json_contains_locale};
//!
//! NewsItem::query().filter(where_locale("name", "en")).get().await?;
//! NewsItem::query().filter(where_json_contains_locale("name", "en", "Hello", "=")).get().await?;
//! ```
//!
//! The column and locale become a JSON path (`name->en`), as in PHP, so pass names your code
//! chooses, never request input.

use laravel::db::{Condition, Expr, IntoExpr, all, any, col};
use serde_json::Value;

use crate::config;

/// Rows with a translation of `column` for `locale`: `whereLocale`.
pub fn where_locale(column: &str, locale: &str) -> Condition {
    col(format!("{column}->{locale}")).is_not_null()
}

/// Rows with a translation of `column` for any of `locales`: `whereLocales`.
pub fn where_locales(column: &str, locales: &[&str]) -> Condition {
    any(locales.iter().map(|locale| where_locale(column, locale)))
}

/// Rows whose translation of `column` for `locale` compares to `value` with `operand` (`=`,
/// `!=`, `<>`, `<`, `<=`, `>`, `>=` or `like`): `whereJsonContainsLocale`.
///
/// # Panics
///
/// Panics on any other operand.
pub fn where_json_contains_locale(column: &str, locale: &str, value: impl Into<Value>, operand: &str) -> Condition {
    compare(column, locale, value.into(), operand)
}

/// Rows whose translation of `column` for any of `locales` compares to `value`:
/// `whereJsonContainsLocales`.
///
/// # Panics
///
/// Panics on an operand [`where_json_contains_locale`] doesn't take.
pub fn where_json_contains_locales(
    column: &str,
    locales: &[&str],
    value: impl Into<Value>,
    operand: &str,
) -> Condition {
    let value = value.into();
    any(locales
        .iter()
        .map(|locale| compare(column, locale, value.clone(), operand)))
}

/// Rows whose translation of any of `columns`, in any of `locales`, contains `search`,
/// ignoring case: `whereTranslationLike`. Without `locales`, the configured
/// [`locales`](crate::TranslatableConfig::locales) are searched, or the current locale when none
/// are configured. As in PHP, `%` and `_` in `search` are wildcards. No columns or no locales
/// match nothing.
pub fn where_translation_like(columns: &[&str], search: &str, locales: Option<&[&str]>) -> Condition {
    let configured;
    let current;
    let locales: Vec<&str> = match locales {
        Some(locales) => locales.to_vec(),
        None => {
            configured = config::current().locales;
            if configured.is_empty() {
                current = config::locale();
                vec![current.as_str()]
            } else {
                configured.iter().map(String::as_str).collect()
            }
        }
    };

    let pattern = format!("%{search}%");
    let mut conditions = Vec::new();
    for column in columns {
        for locale in &locales {
            let path = format!("{column}->{locale}");
            conditions.push(all([col(&path).is_not_null(), col(&path).like(pattern.clone())]));
        }
    }

    // PHP's `whereRaw('1 = 0')`: `any` of nothing matches nothing.
    any(conditions)
}

fn compare(column: &str, locale: &str, value: Value, operand: &str) -> Condition {
    let path = col(format!("{column}->{locale}"));
    // A JSON path reads text, numbers and booleans, so bind scalars as themselves rather than as
    // JSON documents, as PHP's query builder does.
    let value: Expr = match value {
        Value::String(text) => text.into_expr(),
        Value::Bool(boolean) => boolean.into_expr(),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => integer.into_expr(),
            None => number.as_f64().unwrap_or_default().into_expr(),
        },
        other => other.into_expr(),
    };
    match operand {
        "=" => path.eq(value),
        "!=" | "<>" => path.ne(value),
        "<" => path.lt(value),
        "<=" => path.le(value),
        ">" => path.gt(value),
        ">=" => path.ge(value),
        "like" => path.like(value),
        other => panic!("unsupported operand `{other}` for a translation query"),
    }
}
