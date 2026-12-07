//! Resend API client for Laravel for Rust: emails, batch sends, domains, API keys, audiences,
//! contacts, segments, broadcasts, templates and webhooks.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `RESEND_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResendConfig {
    /// `RESEND_API_KEY`, sent as a bearer token.
    pub api_key: String,
    /// `RESEND_BASE_URL`, default `https://api.resend.com`.
    pub base_url: String,
}

impl Default for ResendConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.resend.com".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum ResendError {
    /// Resend refused the call: its `message` (or `name`), the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for ResendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Resend request failed: {error}"),
        }
    }
}

impl std::error::Error for ResendError {}

pub type Result<T> = std::result::Result<T, ResendError>;

/// A JSON object of the pairs whose value is set.
fn fields<const N: usize>(pairs: [(&str, Option<Value>); N]) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .filter_map(|(k, v)| Some((k.to_owned(), v?)))
            .collect::<Map<_, _>>(),
    )
}

fn limit(limit: Option<u32>) -> Vec<(&'static str, String)> {
    limit
        .map(|n| vec![("limit", n.to_string())])
        .unwrap_or_default()
}

/// `attributes` with `required` written over it.
fn merged(attributes: Value, required: Value) -> Value {
    let mut map = match attributes {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    if let Value::Object(required) = required {
        map.extend(required);
    }
    Value::Object(map)
}

/// Resend API client.
#[derive(Debug, Clone, Default)]
pub struct Resend {
    config: ResendConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Resend {
    #[must_use]
    pub fn new(config: ResendConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .token(&self.config.api_key)
            .accept_json();
        let response = request(pending).send().await.map_err(ResendError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["name"].as_str())
                .map_or_else(
                    || format!("Resend API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(ResendError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.patch(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    // Emails

    /// `{"from", "to", "subject", "html"|"text", ...}` as the API takes it.
    pub async fn send_email(&self, payload: Value) -> Result<Value> {
        self.post("/emails", payload).await
    }

    /// Up to 100 emails in one call.
    pub async fn send_batch(&self, emails: Value) -> Result<Value> {
        self.post("/emails/batch", emails).await
    }

    pub async fn emails(&self, max: Option<u32>) -> Result<Value> {
        self.get("/emails", limit(max)).await
    }

    pub async fn email(&self, id: &str) -> Result<Value> {
        self.get(&format!("/emails/{id}"), Vec::new()).await
    }

    /// Cancel a scheduled email.
    pub async fn cancel_email(&self, id: &str) -> Result<Value> {
        self.post(&format!("/emails/{id}/cancel"), json!({})).await
    }

    // Domains

    pub async fn domains(&self, max: Option<u32>) -> Result<Value> {
        self.get("/domains", limit(max)).await
    }

    pub async fn domain(&self, id: &str) -> Result<Value> {
        self.get(&format!("/domains/{id}"), Vec::new()).await
    }

    /// `region`: `us-east-1`, `eu-west-1`, ...
    pub async fn create_domain(&self, name: &str, region: Option<&str>) -> Result<Value> {
        let body = fields([
            ("name", Some(json!(name))),
            ("region", region.map(Value::from)),
        ]);
        self.post("/domains", body).await
    }

    pub async fn verify_domain(&self, id: &str) -> Result<Value> {
        self.post(&format!("/domains/{id}/verify"), json!({})).await
    }

    pub async fn delete_domain(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/domains/{id}")).await
    }

    // API keys

    pub async fn api_keys(&self) -> Result<Value> {
        self.get("/api-keys", Vec::new()).await
    }

    /// `permission`: `full_access` or `sending_access` (optionally limited to `domain_id`).
    pub async fn create_api_key(
        &self,
        name: &str,
        permission: Option<&str>,
        domain_id: Option<&str>,
    ) -> Result<Value> {
        let body = fields([
            ("name", Some(json!(name))),
            ("permission", permission.map(Value::from)),
            ("domain_id", domain_id.map(Value::from)),
        ]);
        self.post("/api-keys", body).await
    }

    pub async fn delete_api_key(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/api-keys/{id}")).await
    }

    // Audiences and contacts

    pub async fn audiences(&self) -> Result<Value> {
        self.get("/audiences", Vec::new()).await
    }

    pub async fn audience(&self, id: &str) -> Result<Value> {
        self.get(&format!("/audiences/{id}"), Vec::new()).await
    }

    pub async fn create_audience(&self, name: &str) -> Result<Value> {
        self.post("/audiences", json!({ "name": name })).await
    }

    pub async fn delete_audience(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/audiences/{id}")).await
    }

    pub async fn contacts(&self, audience_id: &str, max: Option<u32>) -> Result<Value> {
        self.get(&format!("/audiences/{audience_id}/contacts"), limit(max))
            .await
    }

    pub async fn contact(&self, audience_id: &str, id: &str) -> Result<Value> {
        self.get(
            &format!("/audiences/{audience_id}/contacts/{id}"),
            Vec::new(),
        )
        .await
    }

    pub async fn create_contact(
        &self,
        audience_id: &str,
        email: &str,
        contact: &Contact,
    ) -> Result<Value> {
        let mut body = contact.body();
        body["email"] = json!(email);
        self.post(&format!("/audiences/{audience_id}/contacts"), body)
            .await
    }

    pub async fn update_contact(
        &self,
        audience_id: &str,
        id: &str,
        contact: &Contact,
    ) -> Result<Value> {
        self.patch(
            &format!("/audiences/{audience_id}/contacts/{id}"),
            contact.body(),
        )
        .await
    }

    pub async fn delete_contact(&self, audience_id: &str, id: &str) -> Result<Value> {
        self.delete(&format!("/audiences/{audience_id}/contacts/{id}"))
            .await
    }

    // Segments

    pub async fn segments(&self, max: Option<u32>) -> Result<Value> {
        self.get("/segments", limit(max)).await
    }

    pub async fn segment(&self, id: &str) -> Result<Value> {
        self.get(&format!("/segments/{id}"), Vec::new()).await
    }

    pub async fn create_segment(&self, name: &str) -> Result<Value> {
        self.post("/segments", json!({ "name": name })).await
    }

    pub async fn delete_segment(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/segments/{id}")).await
    }

    // Broadcasts

    pub async fn broadcasts(&self, max: Option<u32>) -> Result<Value> {
        self.get("/broadcasts", limit(max)).await
    }

    pub async fn broadcast(&self, id: &str) -> Result<Value> {
        self.get(&format!("/broadcasts/{id}"), Vec::new()).await
    }

    /// `attributes`: `html`, `text`, `name`, `reply_to`, ...
    pub async fn create_broadcast(
        &self,
        segment_id: &str,
        from: &str,
        subject: &str,
        attributes: Value,
    ) -> Result<Value> {
        let body = merged(
            attributes,
            json!({ "segment_id": segment_id, "from": from, "subject": subject }),
        );
        self.post("/broadcasts", body).await
    }

    /// Send now, or at `scheduled_at` (ISO 8601 or natural language like `in 1 hour`).
    pub async fn send_broadcast(&self, id: &str, scheduled_at: Option<&str>) -> Result<Value> {
        let body = fields([("scheduled_at", scheduled_at.map(Value::from))]);
        self.post(&format!("/broadcasts/{id}/send"), body).await
    }

    pub async fn delete_broadcast(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/broadcasts/{id}")).await
    }

    // Templates

    /// Cursor paging with `after` / `before` template ids.
    pub async fn templates(
        &self,
        max: Option<u32>,
        after: Option<&str>,
        before: Option<&str>,
    ) -> Result<Value> {
        let mut query = limit(max);
        query.extend(after.map(|v| ("after", v.to_owned())));
        query.extend(before.map(|v| ("before", v.to_owned())));
        self.get("/templates", query).await
    }

    pub async fn template(&self, id: &str) -> Result<Value> {
        self.get(&format!("/templates/{id}"), Vec::new()).await
    }

    pub async fn create_template(
        &self,
        name: &str,
        html: &str,
        attributes: Value,
    ) -> Result<Value> {
        let body = merged(attributes, json!({ "name": name, "html": html }));
        self.post("/templates", body).await
    }

    pub async fn update_template(&self, id: &str, attributes: Value) -> Result<Value> {
        self.patch(&format!("/templates/{id}"), attributes).await
    }

    pub async fn delete_template(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/templates/{id}")).await
    }

    pub async fn publish_template(&self, id: &str) -> Result<Value> {
        self.post(&format!("/templates/{id}/publish"), json!({}))
            .await
    }

    pub async fn duplicate_template(&self, id: &str) -> Result<Value> {
        self.post(&format!("/templates/{id}/duplicate"), json!({}))
            .await
    }

    // Webhooks

    pub async fn webhooks(&self) -> Result<Value> {
        self.get("/webhooks", Vec::new()).await
    }

    pub async fn webhook(&self, id: &str) -> Result<Value> {
        self.get(&format!("/webhooks/{id}"), Vec::new()).await
    }

    /// `events` default to `email.sent`, `email.delivered`, `email.bounced`.
    pub async fn create_webhook(&self, url: &str, events: Option<&[&str]>) -> Result<Value> {
        let events = events.unwrap_or(&["email.sent", "email.delivered", "email.bounced"]);
        self.post("/webhooks", json!({ "url": url, "events": events }))
            .await
    }

    pub async fn delete_webhook(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/webhooks/{id}")).await
    }
}

/// Contact fields; unset ones are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contact {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub unsubscribed: Option<bool>,
}

impl Contact {
    fn body(&self) -> Value {
        fields([
            ("first_name", self.first_name.clone().map(Value::from)),
            ("last_name", self.last_name.clone().map(Value::from)),
            ("unsubscribed", self.unsubscribed.map(Value::from)),
        ])
    }
}

/// Reads `RESEND_*` and registers a shared [`Resend`] (`Inject<Resend>`).
pub struct ResendServiceProvider;

impl ServiceProvider for ResendServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = ResendConfig::default();
        config.set(ResendConfig {
            api_key: env.get("RESEND_API_KEY").unwrap_or_default(),
            base_url: env
                .get::<String>("RESEND_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ResendConfig>().clone();
        app.instance(Resend::new(config));
    }
}
