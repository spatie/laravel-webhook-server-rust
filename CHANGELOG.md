# Changelog

All notable changes to `spatie-laravel-webhook-server` will be documented in this file.

## 0.1.1 - 2026-12-01

- Use Laravel's clock for timestamp headers and absolute Retry-After dates so delivery follows application time travel.
- Use native test application defaults and cover exact timestamp and retry-delay values with a frozen clock.

## 0.1.0 - 2026-12-01

- Initial release with Laravel HTTP delivery, native queued jobs, signing, retry policies, events and replaceable application services.
