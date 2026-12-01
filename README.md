# Send signed webhooks from Laravel Rust apps

Send JSON or raw webhooks through Laravel's HTTP client and queue, with signed payloads, retries and delivery events.

```rust,no_run
# async fn example() -> laravel::Result<()> {
use serde_json::json;
use spatie_laravel_webhook_server::WebhookCall;

WebhookCall::create()
    .url("https://other-app.com/webhooks")
    .payload(json!({"order_id": 123}))
    .use_secret("your-shared-secret")
    .dispatch()
    .await?;
# Ok(())
# }
```

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-webhook-server-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-webhook-server-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

Read the [documentation on our website](https://spatie.be/docs/laravel-webhook-server-rust/v1/introduction).

Install the package with Cargo:

```sh
cargo add spatie-laravel-webhook-server
```

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-webhook-server-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
