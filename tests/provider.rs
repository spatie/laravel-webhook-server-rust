//! Package registration through the native application lifecycle.

use laravel::{Application, config::Env};
use spatie_laravel_webhook_server::{Config, service_provider};

#[tokio::test]
async fn registers_package_defaults() {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .create();

    assert_eq!(app.config().section::<Config>().tries, 3);
}

#[tokio::test]
async fn application_configuration_overrides_package_defaults() {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(|config, _| {
            config.set(Config {
                tries: 7,
                ..Config::default()
            });
        })
        .create();

    assert_eq!(app.config().section::<Config>().tries, 7);
}
