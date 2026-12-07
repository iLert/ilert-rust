# ilert-rust CHANGELOG

## 2026-12-07, Version 5.2.1

* removed the unused `env_logger` dependency, so it is no longer compiled into your project. ilert now enables the `std` feature of `log` itself, as `env_logger` did before
* updated `base64` to 0.23 (internal use only)
* the license in the package metadata is now `MIT OR Apache-2.0` instead of `MIT`, as the README and the license files already said; `LICENSE-APACHE` now contains the full license text
* code formatted with rustfmt; clippy findings fixed without API changes
* the `Debug` output of `ILert` no longer contains the API key or the password, and the `Authorization` header is marked as sensitive
* error messages and debug log lines no longer contain the integration key of heartbeat URLs and custom event paths (`/v1/events/<type>/<key>`): everything after `/heartbeats/`, `/pings/` or `/events/` is replaced by `<redacted>`. The `Debug` output of request builders (path and body) and of results (URL and body) can still contain an integration key
* documented that `execute()` returns `Ok` with `body_raw` and `body_json` set to `None` when the response body could not be read completely
* an API key or `caller_agent` with characters that are not allowed in an HTTP header, such as line breaks, now makes `execute()` (API key) or `new_with_opts` (`caller_agent`) return an error instead of panicking
* documented every public item, including that the ilert events API currently rejects `COMMENT` events
* added `examples/quickstart.rs`; the README examples are updated to the current API
* releases are published from GitHub Actions with crates.io trusted publishing

## 2026-05-02, Version 5.2.0

* added optional `caller_agent` parameter to `new_with_opts` to allow callers to identify themselves in the User-Agent header (e.g. `ilagent/0.9.0 ilert-rust/5.2.0`)

## 2026-03-19, Version 5.1.0

* bumped dependencies
* added tests and wiremock tests for certain endpoints
* added new escalation policy resolve and level endpoints
* added user by email endpoint

## 2024-10-07, Version 4.1.0

* pub access to builder fields

## 2024-10-02, Version 4.0.0

* **BREAKING** moved from blocking to async client, you now need an async context and to `.await` the `.execute()` call
* bumped dependencies

## 2023-05-13, Version 3.2.0

* added filter(key, val) option for all get operations

## 2023-05-13, Version 3.1.0

* added alert accept and resolve operations

## 2023-05-12, Version 3.0.0

* updated dependencies
* fixed a few occurrences of `iLert` -> `ilert` due to rebranding, however decided to keep core structs on `ILert..` as `Ilert` is not much better
* added endpoints to handle `/api/alerts`
* added endpoints to handle `/api/incidents`
* added endpoints to handle `/api/services`
* added traits to support **PUT** and **DELETE** operations in builder style
* added skip() and limit() options to .get() builders
* created client.create() in favor of client.post(); `post()` is now deprecated
* set default timeout to 25 seconds, was 10 seconds
* **BREAKING** renamed `ScheduleApiResource` to `ScheduleGetApiResource`
* **BREAKING** renamed `UserApiResource` to `UserGetApiResource`

## 2021-11-01, Version 2.0.0

* **BREAKING** adjusted client to the new iLert API version `/api/v1` -> `/api`
* **BREAKING** incident_key has been renamed to alert_key
* **BREAKING** event property summary moved from &str -> Option<String>
* added new COMMENT event type
* added new event properties comments and routing_key

## 2020-07-13, Version 1.0.0

* **BREAKING** event split into event, event_with_details
* event_with_details allows for full event including priority, links, images and custom details

## 2020-07-09, Version 0.3.0

* moved to new domain
* added heartbeat
* upgraded deps
* added debug log to urls

## 2020-05-13, Version 0.2.3

* starting the changelog
