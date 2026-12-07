![Laravel Rust Resend](banners/laravel-rust-resend.png)

# Laravel Rust Resend

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-resend?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-resend/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-resend/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-resend/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-resend?style=flat-square)](LICENSE.md)

[Resend](https://resend.com/) API client for [Laravel for Rust](https://laravel.com/rust): emails, batch sends, domains, API keys, audiences, contacts, segments, broadcasts, templates and webhooks.

Rust port of [jeffersongoncalves/laravel-resend](https://github.com/jeffersongoncalves/laravel-resend). The resource objects are flattened into methods (`emails().send()` → `send_email()`); failures are `Err` with Resend's status and message.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-resend = { git = "https://github.com/jeffersongoncalves/laravel-rust-resend" }
```

```rust
providers.add(laravel_rust_resend::ResendServiceProvider);
```

| Env | Default | |
|---|---|---|
| `RESEND_API_KEY` | empty | Bearer token |
| `RESEND_BASE_URL` | `https://api.resend.com` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_resend::{Contact, Resend};
use serde_json::json;

async fn mail(resend: Inject<Resend>) -> laravel::Result<()> {
    resend
        .send_email(json!({
            "from": "Acme <hello@acme.com>",
            "to": ["ann@example.com"],
            "subject": "Welcome",
            "html": "<p>Thanks for joining!</p>",
        }))
        .await?;
    resend
        .create_contact("aud_123", "ann@example.com", &Contact { first_name: Some("Ann".into()), ..Contact::default() })
        .await?;
    let broadcast = resend.create_broadcast("seg_123", "news@acme.com", "December news", json!({ "html": "<p>..</p>" })).await?;
    resend.send_broadcast(broadcast["id"].as_str().unwrap_or_default(), Some("in 1 hour")).await?;
    Ok(())
}
```

| Area | Calls |
|---|---|
| Emails | `send_email`, `send_batch`, `emails(limit)`, `email(id)`, `cancel_email(id)` |
| Domains | `domains(limit)`, `domain`, `create_domain(name, region)`, `verify_domain`, `delete_domain` |
| API keys | `api_keys`, `create_api_key(name, permission, domain_id)`, `delete_api_key` |
| Audiences | `audiences`, `audience`, `create_audience`, `delete_audience` |
| Contacts | `contacts(audience, limit)`, `contact`, `create_contact`, `update_contact`, `delete_contact` |
| Segments | `segments(limit)`, `segment`, `create_segment`, `delete_segment` |
| Broadcasts | `broadcasts(limit)`, `broadcast`, `create_broadcast`, `send_broadcast(id, scheduled_at)`, `delete_broadcast` |
| Templates | `templates(limit, after, before)`, `template`, `create_template`, `update_template`, `delete_template`, `publish_template`, `duplicate_template` |
| Webhooks | `webhooks`, `webhook`, `create_webhook(url, events)`, `delete_webhook` |

Every call returns the API's JSON as `serde_json::Value`; `get/post/patch/delete` reach any other endpoint.

## Errors

`Result<Value, ResendError>`: `Api { status, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
