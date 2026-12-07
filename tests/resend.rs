use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_resend::{Contact, Resend, ResendConfig, ResendError};
use serde_json::{Value, json};

fn resend() -> Resend {
    Resend::new(ResendConfig {
        api_key: "re_key".into(),
        ..ResendConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": "x1" }));
            let resend = resend();
            let sent = resend
                .send_email(json!({ "from": "a@acme.com", "to": ["b@acme.com"], "subject": "Hi", "html": "<p>Hi</p>" }))
                .await?;
            assert_eq!(sent["id"], "x1");
            resend
                .create_contact("aud_1", "ann@acme.com", &Contact { first_name: Some("Ann".into()), ..Contact::default() })
                .await?;
            resend.emails(Some(10)).await?;
            resend.create_broadcast("seg_1", "a@acme.com", "News", json!({ "html": "<p>x</p>", "subject": "ignored" })).await?;
            resend.create_webhook("https://acme.com/hook", None).await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.resend.com/emails");
            assert_eq!(sent[0].header("authorization"), Some("Bearer re_key"));
            assert_eq!(sent[1].url(), "https://api.resend.com/audiences/aud_1/contacts");
            assert_eq!(sent[1].json::<Value>().unwrap(), json!({ "first_name": "Ann", "email": "ann@acme.com" }));
            assert_eq!(sent[2].url(), "https://api.resend.com/emails?limit=10");
            assert_eq!(
                sent[3].json::<Value>().unwrap(),
                json!({ "html": "<p>x</p>", "subject": "News", "segment_id": "seg_1", "from": "a@acme.com" })
            );
            assert_eq!(
                sent[4].json::<Value>().unwrap()["events"],
                json!(["email.sent", "email.delivered", "email.bounced"])
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(422)
                    .json(json!({ "statusCode": 422, "name": "validation_error", "message": "Invalid `to` field." })),
            );
            match resend().send_email(json!({})).await {
                Err(ResendError::Api { status, message, .. }) => {
                    assert_eq!((status, message.as_str()), (422, "Invalid `to` field."));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
