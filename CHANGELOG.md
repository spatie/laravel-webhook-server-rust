# Changelog

All notable changes to `spatie-laravel-webhook-server` will be documented in this file.

## 0.1.4 - 2026-12-18

- Require Package Tools 0.1.10 and Laravel Rust 0.3 or later.
- Identify this package by its `Config` type so Laravel Rust 0.4 retains its defaults when nested alongside other packages. The public provider function signature stays unchanged.

## 0.1.2 - Unreleased

- Allow Laravel Rust and package-tools releases below 1.0 while retaining the existing minimum versions.
- Add lowest/latest Laravel Rust compatibility checks and refresh the yanked pin-project-lite lockfile dependency.

## 0.1.1 - 2026-12-01

- Use Laravel's clock for timestamp headers and absolute Retry-After dates so delivery follows application time travel.
- Use native test application defaults and cover exact timestamp and retry-delay values with a frozen clock.

## 0.1.0 - 2026-12-01

- Initial release with Laravel HTTP delivery, native queued jobs, signing, retry policies, events and replaceable application services.
