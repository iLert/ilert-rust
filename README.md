<p align="center">
  <a href="https://www.ilert.com">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/iLert/ilert-rust/HEAD/.github/assets/ilert-logo-dark-mode.svg">
      <img alt="ilert" src="https://raw.githubusercontent.com/iLert/ilert-rust/HEAD/.github/assets/ilert-logo.svg" width="160">
    </picture>
  </a>
</p>

<h1 align="center">ilert Rust client</h1>

<p align="center">
  The official asynchronous Rust client for the ilert REST API.
</p>

<p align="center">
  <a href="https://crates.io/crates/ilert"><img alt="crates.io" src="https://img.shields.io/crates/v/ilert"></a>
  <a href="https://docs.rs/ilert"><img alt="docs.rs" src="https://img.shields.io/docsrs/ilert"></a>
  <a href="https://github.com/iLert/ilert-rust/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/iLert/ilert-rust/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="https://blog.rust-lang.org/2025/06/26/Rust-1.88.0/"><img alt="rustc 1.88+" src="https://img.shields.io/badge/rustc-1.88+-blue"></a>
  <a href="#license"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="https://docs.rs/ilert">API documentation</a> ·
  <a href="https://docs.ilert.com/developer-docs/rest-api/api-reference">ilert API reference</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

ilert-rust sends events to ilert alert sources, pings heartbeats, reads alerts, incidents, services, users, schedules and escalation policies, and changes alerts, incidents, services and escalation policies. The client is asynchronous and built on [reqwest](https://crates.io/crates/reqwest), so calls run inside a [Tokio](https://tokio.rs) 1.x runtime; outside a Tokio runtime context, `execute()` panics.

## Requirements

- Rust 1.88 or later (see [Versioning](#versioning)).
- A Tokio 1.x runtime, which reqwest requires.
- An ilert API key for the REST API calls. Sending events and pinging heartbeats only needs the integration key of the alert source or heartbeat monitor.

## Install

```sh
cargo add ilert
cargo add tokio --features macros,rt-multi-thread
cargo add serde_json # for custom details in events
```

## Quick start

The example opens a real alert, so use an alert source whose escalation policy notifies no one.

```rust
use ilert::ilert::ILert;
use ilert::ilert_builders::{AlertGetApiResource, EventApiResource, ILertEventType};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = ILert::new()?;
    client.auth_via_token("your-api-key")?; // the key without "Bearer "

    // Open an alert on an API alert source.
    let result = client
        .create()
        .event(
            "your-integration-key",
            ILertEventType::ALERT,
            Some("Host srv/mail01 is CRITICAL".to_string()),
            Some("srv/mail01".to_string()), // alert key: later events with it go to this open alert
        )
        .execute()
        .await?;
    println!("{}", result.status); // 202 Accepted

    // Resolve it with an event with the same alert key.
    client
        .create()
        .event("your-integration-key", ILertEventType::RESOLVE, None, Some("srv/mail01".to_string()))
        .execute()
        .await?;

    // List the pending alerts through the REST API, which needs the API key.
    let alerts = client.get().filter("states", "PENDING").alerts().execute().await?;
    println!("{:?}", alerts.body_json);
    Ok(())
}
```

[`examples/quickstart.rs`](examples/quickstart.rs) runs a longer flow against your account: it also looks up the alert, accepts and resolves it by its ID, lists users and, if `ILERT_HEARTBEAT_KEY` is set, pings that heartbeat monitor. It opens a real alert as well:

```sh
ILERT_API_TOKEN=... ILERT_INTEGRATION_KEY=... cargo run --example quickstart
```

## Configuration

`ILert::new()` uses the defaults. `ILert::new_with_opts(host, hbt_host, timeout_sec, caller_agent)` overrides them; pass `None` to keep a default.

| Option | Default | Description |
| --- | --- | --- |
| `host` | `https://api.ilert.com` | Base URL of the ilert API. |
| `hbt_host` | `https://beat.ilert.com` | Base URL for heartbeat monitor pings. |
| `timeout_sec` | `25` | Request timeout in seconds. |
| `caller_agent` | none | Prepended to the `User-Agent` header, e.g. `my-tool/1.0 ilert-rust/5.2.1`. |

Authenticate with an API key: `client.auth_via_token(key)` sends `Authorization: Bearer <key>`, so pass the key without the `Bearer ` prefix that the value copied from ilert starts with. With the prefix, ilert answers 403. A key with characters that are not allowed in an HTTP header makes `execute()` return an error. `auth_via_user(user, password)` sends legacy Basic authentication.

## Usage

Requests are built with `client.create()` (POST), `client.get()`, `client.update()` (PUT), `client.delete()` and `client.head()`, then sent with `.execute().await`. Bring the trait for the resource into scope, e.g. `EventApiResource` for `.event(...)`.

`execute()` returns `Ok(BaseRequestResult)` for HTTP responses of every status, including 4xx and 5xx:

- Check `result.status`.
- The raw body is in `result.body_raw`; for responses whose `Content-Type` is exactly `application/json`, the parsed body is in `result.body_json`.
- If the body could not be read completely, both are `None`.

An `Err(ILertError)` means one of these:

- the request could not be built;
- no response arrived, for example after a connection error, or a timeout before the response headers, after which the server may still have processed the request;
- a JSON response could not be parsed.

### Events

```rust
use ilert::ilert_builders::{EventApiResource, EventImage, EventLink, ILertEventType, ILertPriority};
use serde_json::json;

// An event with all optional fields
client
    .create()
    .event_with_details(
        "your-integration-key",
        ILertEventType::ALERT,
        Some("Host srv/mail01 is CRITICAL".to_string()),
        Some("srv/mail01".to_string()),                  // alert key
        Some("Disk /var is 98% full".to_string()),       // details
        Some(ILertPriority::LOW),
        Some(vec![EventImage::new("https://example.com/disk.png")]),
        Some(vec![EventLink::new("https://example.com/runbooks/disk")]),
        Some(json!({ "disk": "/var" })),                 // custom details
        None,                                            // routing key
        None,                                            // severity
        None,                                            // labels
        None,                                            // services
    )
    .execute()
    .await?;

// Resolve the alert with the same alert key
client
    .create()
    .event(
        "your-integration-key",
        ILertEventType::RESOLVE,
        None,
        Some("srv/mail01".to_string()),
    )
    .execute()
    .await?;
```

Events are processed asynchronously: the API answers `202 Accepted` before the alert exists.

### Alerts, users and other resources

```rust
use ilert::ilert_builders::{AlertGetApiResource, UserGetApiResource};

// Pending alerts, first page of 25
let alerts = client
    .get()
    .filter("states", "PENDING")
    .skip(0)
    .limit(25)
    .alerts()
    .execute()
    .await?;

// Users, first page of 50
let users = client
    .get()
    .skip(0)
    .limit(50)
    .users()
    .execute()
    .await?;
```

The same pattern covers incidents (`IncidentGetApiResource`, `IncidentPostApiResource`, ...), services (`ServiceGetApiResource`, ...), schedules (`ScheduleGetApiResource`) and escalation policies (`EscalationPolicyGetApiResource`, `EscalationPolicyPutApiResource`). See the [API documentation](https://docs.rs/ilert) for every resource and the [ilert API reference](https://docs.ilert.com/developer-docs/rest-api/api-reference) for request and response fields.

### Heartbeats

```rust
use ilert::ilert_builders::{HeartbeatApiResource, PingApiResource};

// Heartbeat monitor: pings https://beat.ilert.com/api/pings/<key>
client.head().ping("your-heartbeat-monitor-key").execute().await?;

// Legacy heartbeat alert source: pings https://api.ilert.com/api/heartbeats/<key>
// (deprecated in this crate; use heartbeat monitors and ping() for new heartbeats)
#[allow(deprecated)]
client.get().heartbeat("your-heartbeat-alert-source-key").execute().await?;
```

## Versioning

Releases follow [semantic versioning](https://semver.org) and are published to [crates.io](https://crates.io/crates/ilert) from a `vX.Y.Z` tag by the release workflow in this repository, after the tests pass. From 5.2.1 on, every release is listed under [GitHub releases](https://github.com/iLert/ilert-rust/releases) and in [CHANGELOG.md](CHANGELOG.md); some earlier ones are missing from both.

CI tests Rust 1.88, the oldest version the current dependencies build with, and the latest stable release. The crate does not declare a `rust-version`: older Rust versions can work with older versions of the dependencies, but are not tested.

Versions 4 and later are asynchronous. If you need a blocking client, pin `ilert = "3"`; it no longer receives updates.

## Contributing

Bug reports, feature requests and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to build and test the crate, and the [Code of Conduct](CODE_OF_CONDUCT.md).

## Support

- **Bugs and feature requests**: [GitHub issues](https://github.com/iLert/ilert-rust/issues/new/choose).
- **ilert customers**: [support@ilert.com](mailto:support@ilert.com), see [contact options](https://docs.ilert.com/knowledge-base/contact).
- **Security vulnerabilities**: please report them privately, as described in [SECURITY.md](SECURITY.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in ilert-rust by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
