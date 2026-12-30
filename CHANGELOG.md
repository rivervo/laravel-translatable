# Changelog

All notable changes to this package are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

## 0.6.0 — 2026-12-30

- Requires laravel-rust 0.7 (no code changes; laravel-rust 0.6 was skipped). Applications on laravel-rust 0.5 stay on the previous release. Translation fallback is unchanged: as in the PHP package, a missing locale falls back to the configured fallback locale only, so laravel-rust 0.6's change to `zh_TW`/`zh_HK` (no more `lang/zh.json`) doesn't affect translated attributes.
- Cargo.lock updated to the latest compatible dependencies.

## 0.5.0 — 2026-12-24

- Requires laravel-rust 0.5. Applications on laravel-rust 0.4 stay on the previous release.
- The current locale is now Laravel's application locale: `locale()` and `set_locale()` are `laravel::lang::locale()` and `laravel::lang::set_locale()`, and the fallback is `laravel::config().app.fallback_locale`, as the PHP package reads `config('app.locale')` and `config('app.fallback_locale')`. A locale set with `laravel::lang::set_locale` now applies to translations too.
- Removed `TranslatableConfig::locale` and `TranslatableConfig::app_fallback_locale`; set `APP_LOCALE` / `APP_FALLBACK_LOCALE` or `config.app.locale` / `config.app.fallback_locale` instead.

## 0.4.0 — 2026-12-17

- Requires laravel-rust 0.4 (no code changes; thanks @MElkmeshi, #2). Applications on laravel-rust 0.3 stay on the previous release.
- Dependencies updated (`cargo update`): tokio 1.54.2, indexmap 2.15.0 (#1), rand 0.10.5, rustls 0.23.49 and others.

## 0.3.0 — 2026-12-09

- Requires laravel-rust 0.3 (unified database API without sqlx; migrations take `laravel::db::Transaction` instead of `AnyTransaction`). Applications on laravel-rust 0.2 stay on the previous release.

## 0.2.0 — 2026-12-04

- Requires laravel-rust 0.2. Its `laravel::db::migrations!` macro is now declared at module level (`laravel::db::migrations!(fn migrations = "...");`), so applications on laravel-rust 0.1 stay on the previous release.

## 0.1.0 — 2026-12-02

First release.
