//! Delivery contracts through Laravel's real application, HTTP client and queue serialization.

use laravel::{
    Application, event,
    http::client,
    queue::{self, Attempt, Queueable, job},
    testing::RunsJobs,
};
use serde_json::json;
use spatie_laravel_webhook_server::*;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

fn application(config: Config) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("QUEUE_CONNECTION", "discard")
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(move |settings, _| {
            settings.set(config);
        })
        .create()
}

fn call() -> WebhookCall {
    WebhookCall::with_config(Config::default())
        .url("https://receiver.test/hook")
        .payload(json!({"order_id":123}))
        .use_secret("secret")
}

#[tokio::test]
async fn signs_exact_bytes_and_sends_them_through_the_framework_client() {
    let app = application(Config::default());
    app.travel_to(
        "2023-11-14T22:13:20Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    app.scope(async || {
        let http = client::fake()
            .prevent_stray_requests()
            .with("*", client::response().status(204));
        let events = event::fake();
        WebhookCall::create()
            .url("https://receiver.test/hook")
            .payload(json!({"order_id":123}))
            .use_secret("secret")
            .meta(json!({"local":true}))
            .with_tags(vec!["orders".into()])
            .uuid("delivery-42")
            .use_timestamp(true)
            .dispatch_sync()
            .await
            .unwrap();
        http.assert_sent_count(1).assert_sent(|request| {
            request.body() == br#"{"order_id":123}"#
                && request.header("signature")
                    == Some("f98492c5b05f98e6d0afc0c4a4200bed8feeef83385d010403631330db35c6d6")
                && request.header("webhook-id") == Some("delivery-42")
                && request.header("timestamp") == Some("1700000000")
        });
        events
            .assert_not_dispatched::<DispatchingWebhookCallEvent>()
            .assert_dispatched_where::<WebhookCallSucceededEvent>(|event| {
                event.0.webhook.meta == json!({"local":true})
                    && event.0.webhook.tags == ["orders"]
                    && event.0.response.as_ref().unwrap().status == 204
                    && event.0.attempt == 1
            });
    })
    .await;
}

#[tokio::test]
async fn queue_dispatch_preserves_routing_and_id_without_serializing_the_secret() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().prevent_stray_requests();
        let queue = queue::fake();
        let events = event::fake();
        call()
            .on_queue("priority")
            .on_connection(Some("redis".into()))
            .uuid("delivery-9")
            .with_header("webhook-ID", "explicit-id")
            .dispatch()
            .await
            .unwrap();
        queue.assert_pushed_where::<CallWebhookJob>(|pushed| {
            pushed.queue() == "priority"
                && pushed.connection() == "redis"
                && pushed.webhook.uuid == "delivery-9"
                && pushed.webhook.headers["webhook-ID"] == "explicit-id"
        });
        let stored = queue.pushed::<CallWebhookJob>()[0].webhook.clone();
        assert!(!serde_json::to_string(&stored).unwrap().contains("secret"));
        http.assert_nothing_sent();
        events.assert_dispatched_times::<DispatchingWebhookCallEvent>(1);
    })
    .await;
}

#[tokio::test]
async fn raw_binary_bytes_survive_queue_serialization_and_retries_unchanged() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().with("*", client::sequence().push(503).push(204));
        let events = event::fake();
        let webhook = call()
            .send_raw_body(vec![0, 255, b'w', b'e', b'b', b'h', b'o', b'o', b'k'])
            .with_header("content-type", "application/octet-stream")
            .prepare()
            .unwrap();
        app.job(CallWebhookJob::from(webhook.clone()))
            .await
            .assert_released_after(Duration::from_secs(10));
        app.job(CallWebhookJob::from(webhook))
            .attempt(2)
            .await
            .assert_succeeded();
        http.assert_sent_count(2);
        assert!(
            http.sent()
                .iter()
                .all(|request| request.body() == b"\0\xffwebhook"
                    && request.header("signature")
                        == Some(
                            "f6599ea89db655d36bb5a4691fc8bce28a79c89720fe3b49722b47485db6fed9"
                        )
                    && request.header("content-type") == Some("application/octet-stream"))
        );
        events
            .assert_dispatched_times::<WebhookCallFailedEvent>(1)
            .assert_not_dispatched::<FinalWebhookCallFailedEvent>()
            .assert_dispatched_times::<WebhookCallSucceededEvent>(1);
    })
    .await;
}

#[tokio::test]
async fn retry_policy_stops_excluded_statuses_and_honors_the_last_attempt() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().with("*", 422);
        let events = event::fake();
        let excluded = call().retry_on(Some(vec![503])).prepare().unwrap();
        app.job(CallWebhookJob::from(excluded))
            .await
            .assert_deleted();
        let exhausted = call()
            .maximum_tries(2)
            .throw_exception_on_failure(true)
            .prepare()
            .unwrap();
        app.job(CallWebhookJob::from(exhausted))
            .attempt(2)
            .await
            .assert_failed_with::<Error>();
        http.assert_sent_count(2);
        events.assert_dispatched_times::<FinalWebhookCallFailedEvent>(2);
    })
    .await;
}

#[tokio::test]
async fn synchronous_failure_is_final_and_never_loops() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().with("*", 503);
        let events = event::fake();
        call().maximum_tries(8).dispatch_sync().await.unwrap();
        assert!(
            call()
                .throw_exception_on_failure(true)
                .dispatch_sync()
                .await
                .is_err()
        );
        http.assert_sent_count(2);
        events
            .assert_dispatched_times::<WebhookCallFailedEvent>(2)
            .assert_dispatched_times::<FinalWebhookCallFailedEvent>(2);
    })
    .await;
}

#[tokio::test]
async fn retry_after_is_a_minimum_after_jitter_and_accepts_http_dates() {
    let app = application(Config::default());
    app.travel_to(
        "1994-11-06T08:49:30Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    app.scope(async || {
        let _http = client::fake().with(
            "*",
            client::response().status(429).header("Retry-After", "87"),
        );
        let webhook = call()
            .respect_retry_after(true)
            .with_jitter(true)
            .prepare()
            .unwrap();
        app.job(CallWebhookJob::from(webhook))
            .await
            .assert_released_after(Duration::from_secs(87));
    })
    .await;
    app.scope(async || {
        let _http = client::fake().with(
            "*",
            client::response()
                .status(503)
                .header("Retry-After", "Sun, 06 Nov 1994 08:51:30 GMT"),
        );
        let webhook = call().respect_retry_after(true).prepare().unwrap();
        app.job(CallWebhookJob::from(webhook))
            .await
            .assert_released_after(Duration::from_secs(120));
    })
    .await;
}

#[tokio::test]
async fn connection_failures_retry_even_when_http_retries_are_disabled() {
    let app = application(Config::default());
    app.scope(async || {
        let _http = client::fake().with("*", client::failed_connection());
        let events = event::fake();
        app.job(CallWebhookJob::from(
            call().retry_on(Some(vec![])).prepare().unwrap(),
        ))
        .await
        .assert_released_after(Duration::from_secs(10));
        events.assert_dispatched_where::<WebhookCallFailedEvent>(|event| {
            event.0.response.is_none() && event.0.error_type.as_deref() == Some("transport")
        });
    })
    .await;
}

#[tokio::test]
async fn get_sends_query_parameters_but_signs_the_json_payload() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().with("*", 200);
        call().use_http_verb("get").dispatch_sync().await.unwrap();
        http.assert_sent(|request| {
            request.method() == "GET"
                && request.url() == "https://receiver.test/hook?order_id=123"
                && request.body().is_empty()
                && request.header("signature")
                    == Some("f98492c5b05f98e6d0afc0c4a4200bed8feeef83385d010403631330db35c6d6")
        });
    })
    .await;
}

#[tokio::test]
async fn skipped_dispatches_do_not_validate_or_send() {
    let app = application(Config::default());
    app.scope(async || {
        let http = client::fake().prevent_stray_requests();
        WebhookCall::create().dispatch_if(false).await.unwrap();
        WebhookCall::create().dispatch_unless(true).await.unwrap();
        WebhookCall::create().dispatch_sync_if(false).await.unwrap();
        WebhookCall::create()
            .dispatch_sync_unless(true)
            .await
            .unwrap();
        http.assert_nothing_sent();
    })
    .await;
}

#[test]
fn validates_before_dispatch_and_never_prints_the_signing_secret() {
    assert!(matches!(
        call().url("file:///etc/passwd").prepare(),
        Err(Error::InvalidUrl)
    ));
    assert!(matches!(
        call().maximum_tries(0).prepare(),
        Err(Error::InvalidPolicy)
    ));
    assert!(matches!(
        call().timeout(Duration::ZERO).prepare(),
        Err(Error::InvalidPolicy)
    ));
    assert!(matches!(
        call().use_secret("").prepare(),
        Err(Error::MissingSecret)
    ));
    assert!(matches!(
        call().with_header("X-Test", "a\r\nb").prepare(),
        Err(Error::InvalidRequest(_))
    ));
    let unsigned = call()
        .do_not_sign()
        .with_webhook_id_header(None)
        .prepare()
        .unwrap();
    assert!(
        !unsigned
            .headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case("signature")
                || name.eq_ignore_ascii_case("webhook-id"))
    );
    assert!(!format!("{:?}", call().use_secret("very-private-key")).contains("very-private-key"));
}

#[derive(Debug)]
struct CustomSigner;
impl Signer for CustomSigner {
    fn signature_header_name(&self) -> &str {
        "X-Signed-Url"
    }
    fn calculate_signature(&self, url: &str, body: &[u8], _secret: &[u8]) -> Result<String, Error> {
        Ok(format!("{url}:{}", body.len()))
    }
}
#[derive(Debug)]
struct FixedBackoff;
impl BackoffStrategy for FixedBackoff {
    fn wait_after_attempt(&self, _attempt: u32) -> Duration {
        Duration::from_secs(17)
    }
}
#[derive(Debug)]
struct PrettyJson;
impl BodySerializer for PrettyJson {
    fn serialize(&self, payload: &Payload) -> Result<Vec<u8>, Error> {
        match payload {
            Payload::Json(value) => Ok(serde_json::to_vec_pretty(value)?),
            Payload::Raw(bytes) => Ok(bytes.clone()),
        }
    }
}
#[derive(Debug, Default)]
struct CustomEvents(Mutex<Vec<(EventKind, EventData)>>);
impl WebhookEvents for CustomEvents {
    fn dispatch(&self, kind: EventKind, data: EventData) -> WebhookFuture<'_, laravel::Result<()>> {
        self.0.lock().unwrap().push((kind, data));
        Box::pin(async { Ok(()) })
    }
}
#[derive(Queueable)]
struct CustomJob {
    webhook: PreparedWebhook,
}
#[job(tries = 100)]
impl CustomJob {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        CallWebhookJob::from(self.webhook).run(attempt).await
    }
}

#[tokio::test]
async fn replaces_job_signer_body_serializer_backoff_and_events() {
    let events = Arc::new(CustomEvents::default());
    let mut config = Config {
        signer: Arc::new(CustomSigner),
        serializer: Arc::new(PrettyJson),
        events: events.clone(),
        dispatcher: Arc::new(LaravelDispatcher::new(|webhook| CustomJob { webhook })),
        backoff_strategy: "fixed".into(),
        ..Config::default()
    };
    config
        .backoff_strategies
        .insert("fixed".into(), Arc::new(FixedBackoff));
    let app = application(config);
    app.scope(async || {
        let queue = queue::fake();
        let http = client::fake().with("*", client::sequence().push(503).push(204));
        WebhookCall::create()
            .url("https://receiver.test/custom")
            .payload(json!({"id":5}))
            .use_secret("secret")
            .dispatch()
            .await
            .unwrap();
        queue
            .assert_pushed::<CustomJob>()
            .assert_not_pushed::<CallWebhookJob>();
        let webhook = queue.pushed::<CustomJob>()[0].webhook.clone();
        assert_eq!(webhook.body, b"{\n  \"id\": 5\n}");
        assert_eq!(
            webhook.headers["X-Signed-Url"],
            "https://receiver.test/custom:13"
        );
        drop(queue);
        app.job(CustomJob {
            webhook: webhook.clone(),
        })
        .await
        .assert_released_after(Duration::from_secs(17));
        app.job(CustomJob { webhook })
            .attempt(2)
            .await
            .assert_succeeded();
        http.assert_sent_count(2);
    })
    .await;
    assert_eq!(
        events
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(kind, _)| *kind)
            .collect::<Vec<_>>(),
        [
            EventKind::Dispatching,
            EventKind::Failed,
            EventKind::Succeeded
        ]
    );
}

#[tokio::test]
async fn delivers_a_real_http_request_and_refuses_redirects() {
    use axum::{
        Router,
        body::Bytes,
        http::{HeaderMap, StatusCode},
        routing::{get, post},
    };
    let received = Arc::new(Mutex::new(Vec::new()));
    let captured = received.clone();
    let router = Router::new()
        .route(
            "/hook",
            post(move |headers: HeaderMap, body: Bytes| {
                let captured = captured.clone();
                async move {
                    captured.lock().unwrap().push((headers, body));
                    StatusCode::NO_CONTENT
                }
            }),
        )
        .route(
            "/redirect",
            post(|| async { (StatusCode::TEMPORARY_REDIRECT, [("location", "/hook")]) }),
        )
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(2)).await;
                "late"
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let app = application(Config::default());
    app.scope(async || {
        let events = event::fake();
        call()
            .url(format!("{url}/hook"))
            .dispatch_sync()
            .await
            .unwrap();
        call()
            .url(format!("{url}/redirect"))
            .dispatch_sync()
            .await
            .unwrap();
        let error = call()
            .url(format!("{url}/slow"))
            .use_http_verb("GET")
            .timeout(Duration::from_millis(50))
            .throw_exception_on_failure(true)
            .dispatch_sync()
            .await
            .unwrap_err();
        assert!(error.to_string().contains("timed out"), "{error}");
        events
            .assert_dispatched_times::<WebhookCallSucceededEvent>(1)
            .assert_dispatched_times::<FinalWebhookCallFailedEvent>(2);
    })
    .await;
    let requests = received.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(&requests[0].1[..], br#"{"order_id":123}"#);
    assert_eq!(
        requests[0].0["signature"],
        "f98492c5b05f98e6d0afc0c4a4200bed8feeef83385d010403631330db35c6d6"
    );
    server.abort();
}

#[derive(Default)]
struct ListenerRecords(Mutex<Vec<EventData>>);

#[laravel::event::listener(queued, connection = "sync")]
async fn record_success(
    event: laravel::event::Event<WebhookCallSucceededEvent>,
    records: laravel::container::Inject<ListenerRecords>,
) {
    records.0.lock().unwrap().push(event.0.clone());
}

#[tokio::test]
async fn queued_listeners_preserve_binary_requests_responses_and_repeated_headers() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_services(|services| {
            services.instance(ListenerRecords::default());
        })
        .with_events(|events, _| {
            events.discover(env!("CARGO_CRATE_NAME"));
        })
        .create();
    app.scope(async || {
        let _http = client::fake().with(
            "*",
            client::response()
                .status(202)
                .body(vec![255, 0, 1])
                .header("X-Result", "accepted"),
        );
        call()
            .send_raw_body(vec![0, 255])
            .meta(json!({"tenant":"acme"}))
            .dispatch_sync()
            .await
            .unwrap();
    })
    .await;
    let records = app.resolve::<ListenerRecords>().await;
    let records = records.0.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].webhook.body, [0, 255]);
    assert_eq!(records[0].webhook.meta, json!({"tenant":"acme"}));
    let response = records[0].response.as_ref().unwrap();
    assert_eq!(response.body, [255, 0, 1]);
    assert_eq!(response.headers["x-result"], [b"accepted".to_vec()]);
}
