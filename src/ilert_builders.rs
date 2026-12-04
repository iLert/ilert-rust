//! Request builders, and one trait per API resource and HTTP method.

use base64;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::StatusCode;
use serde_derive::{Deserialize, Serialize};
use serde_json::json;
use serde_json::{Result, Value};
use std::collections::HashMap;

use crate::ilert::ILert;
use crate::ilert_error::{ILertError, ILertResult};
use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::engine::Engine as _;
use std::error::Error;

/// The type of an event sent to an alert source.
pub enum ILertEventType {
    /// Opens an alert, or adds to the open alert with the same alert key.
    ALERT,
    /// Accepts the open alert with the same alert key.
    ACCEPT,
    /// Resolves the open alert with the same alert key.
    RESOLVE,
    /// Adds comments to the open alert with the same alert key.
    ///
    /// The ilert events API currently rejects `COMMENT` events with status 400.
    COMMENT,
}

/// The priority of the alert an event creates.
pub enum ILertPriority {
    /// High priority.
    HIGH,
    /// Low priority.
    LOW,
}

/// An image attached to an event.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EventImage {
    /// URL of the image.
    pub src: String,
    /// Link opened when the image is clicked.
    pub href: Option<String>,
    /// Alternative text of the image.
    pub alt: Option<String>,
}

impl EventImage {
    /// An image with this URL.
    pub fn new(src: &str) -> EventImage {
        EventImage {
            src: src.to_string(),
            href: None,
            alt: None,
        }
    }
}

/// A link attached to an event.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EventLink {
    /// URL of the link.
    pub href: String,
    /// Text shown for the link.
    pub text: Option<String>,
}

impl EventLink {
    /// A link to this URL.
    pub fn new(src: &str) -> EventLink {
        EventLink {
            href: src.to_string(),
            text: None,
        }
    }
}

/// A comment added by a `COMMENT` event.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EventComment {
    /// Name shown as the author of the comment.
    pub creator: String,
    /// Text of the comment.
    pub content: String,
}

impl EventComment {
    /// A comment by `creator` with this text.
    pub fn new(creator: &str, content: &str) -> EventComment {
        EventComment {
            creator: creator.to_string(),
            content: content.to_string(),
        }
    }
}

/// An ilert service affected by an event, referenced by ID or alias.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EventServiceRef {
    /// ID of the service.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// Alias of the service.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

impl EventServiceRef {
    /// A reference by service alias.
    pub fn new(alias: &str) -> EventServiceRef {
        EventServiceRef {
            id: None,
            alias: Some(alias.to_string()),
        }
    }

    /// A reference by service ID.
    pub fn new_with_id(id: i64) -> EventServiceRef {
        EventServiceRef {
            id: Some(id),
            alias: None,
        }
    }
}

impl ILertEventType {
    /// The event type as the API expects it, for example `"ALERT"`.
    pub fn as_str(&self) -> &str {
        match *self {
            ILertEventType::ALERT => "ALERT",
            ILertEventType::ACCEPT => "ACCEPT",
            ILertEventType::RESOLVE => "RESOLVE",
            ILertEventType::COMMENT => "COMMENT",
        }
    }

    // Part of the published API; renaming it to std::str::FromStr would be a breaking change.
    #[allow(clippy::should_implement_trait)]
    /// Parses `"ALERT"`, `"ACCEPT"`, `"RESOLVE"` or `"COMMENT"`.
    pub fn from_str(val: &str) -> ILertResult<ILertEventType> {
        match val {
            "ALERT" => Ok(ILertEventType::ALERT),
            "ACCEPT" => Ok(ILertEventType::ACCEPT),
            "RESOLVE" => Ok(ILertEventType::RESOLVE),
            "COMMENT" => Ok(ILertEventType::COMMENT),
            _ => Err(ILertError::new("Unsupported type value.")),
        }
    }
}

impl ILertPriority {
    /// The priority as the API expects it, `"HIGH"` or `"LOW"`.
    pub fn as_str(&self) -> &str {
        match *self {
            ILertPriority::HIGH => "HIGH",
            ILertPriority::LOW => "LOW",
        }
    }

    // Part of the published API; renaming it to std::str::FromStr would be a breaking change.
    #[allow(clippy::should_implement_trait)]
    /// Parses `"HIGH"` or `"LOW"`.
    pub fn from_str(val: &str) -> ILertResult<ILertPriority> {
        match val {
            "HIGH" => Ok(ILertPriority::HIGH),
            "LOW" => Ok(ILertPriority::LOW),
            _ => Err(ILertError::new("Unsupported type value.")),
        }
    }
}

/// Options of a request being built. The builder methods set them.
#[derive(Debug, Clone)]
pub struct BaseRequestOptions {
    /// Path below `/api`, for example `/alerts`.
    pub path: Option<String>,
    /// Ignored: `execute()` always builds the URL from the API host (the heartbeat host with
    /// `use_hbt_host`) and `path`.
    pub url: Option<String>,
    /// Request headers.
    pub headers: HeaderMap,
    /// Request body (JSON).
    pub body: Option<String>,
    /// Send the request to the heartbeat host instead of the API host.
    pub use_hbt_host: bool,
}

impl Default for BaseRequestOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl BaseRequestOptions {
    /// Empty options.
    pub fn new() -> BaseRequestOptions {
        BaseRequestOptions {
            path: None,
            url: None,
            headers: HeaderMap::new(),
            body: None,
            use_hbt_host: false,
        }
    }
}

/// State shared by all request builders.
#[derive(Debug, Clone)]
pub struct BaseRequestBuilder<'a> {
    _ilert: &'a ILert,
    /// Path, headers and body of the request.
    pub options: BaseRequestOptions,
    /// `start-index` query parameter, set by `skip`.
    pub start_index: Option<i64>,
    /// `max-results` query parameter, set by `limit`.
    pub max_results: Option<i32>,
    /// Further query parameters, set by `filter`.
    pub filters: Option<Vec<(String, String)>>,
}

impl<'a> BaseRequestBuilder<'a> {
    fn new(_ilert: &'a ILert) -> BaseRequestBuilder<'a> {
        BaseRequestBuilder {
            _ilert,
            options: BaseRequestOptions::new(),
            start_index: None,
            max_results: None,
            filters: None,
        }
    }

    fn set_path(&mut self, path: &str) {
        self.options.path = Some(path.to_string());
    }

    fn set_body(&mut self, body: &str) {
        self.options.body = Some(body.to_string());
    }

    fn add_filter(&mut self, key: &str, val: &str) {
        if self.filters.is_none() {
            self.filters = Some(Vec::new());
        }

        self.filters
            .as_mut()
            .unwrap()
            .push((key.to_string(), val.to_string()));
    }
}

/// The response to a request.
///
/// Returned for HTTP responses of every status, including 4xx and 5xx: check
/// [`status`](Self::status).
#[derive(Debug)]
pub struct BaseRequestResult {
    /// The URL that was requested.
    pub url: String,
    /// HTTP status code.
    pub status: StatusCode,
    /// Response headers.
    pub headers: HeaderMap,
    /// Response body as text; `None` for `HEAD` requests and if the body could not be read
    /// completely.
    pub body_raw: Option<String>,
    /// Response body parsed as JSON, for responses whose `Content-Type` header is exactly
    /// `application/json`; `None` otherwise.
    pub body_json: Option<Value>,
}

impl BaseRequestResult {
    fn new(
        url: String,
        status: StatusCode,
        headers: HeaderMap,
        body_raw: Option<String>,
        body_json: Option<Value>,
    ) -> BaseRequestResult {
        BaseRequestResult {
            url,
            status,
            headers,
            body_raw,
            body_json,
        }
    }
}

/// Sends a built request.
#[async_trait]
pub trait BaseRequestExecutor: Send + Sync {
    /// Sends the request.
    ///
    /// Returns `Ok` for HTTP responses of every status, including 4xx and 5xx. Returns `Err` if
    /// the request could not be built, if no response arrived (for example a connection error, or
    /// a timeout before the response headers; the server may have processed the request anyway),
    /// or if a response with the content type `application/json` does not contain valid JSON,
    /// which includes an empty body. If the body could not be read completely, for example
    /// because the connection closed early, the result is `Ok` with `body_raw` and `body_json`
    /// set to `None`.
    async fn execute(&self) -> ILertResult<BaseRequestResult>;
}

fn prepare_generic_request_builder(
    builder: &BaseRequestBuilder,
) -> ILertResult<BaseRequestOptions> {
    let ilertref = builder._ilert;
    let mut options = builder.options.clone();

    if builder.options.path.is_none() {
        return Err(ILertError::new("Failed to build url, path missing."));
    }

    let url = match builder.options.use_hbt_host {
        true => ilertref.build_hbt_url(builder.options.path.as_ref().unwrap().as_str()),
        false => ilertref.build_url(builder.options.path.as_ref().unwrap().as_str()),
    };
    options.url = Some(url);

    if let Some(token) = ilertref.api_token.clone() {
        let mut value =
            HeaderValue::from_str(format!("Bearer {}", token).as_str()).map_err(|_| {
                ILertError::new(
                    "The API key contains characters that are not allowed in an HTTP header.",
                )
            })?;
        value.set_sensitive(true);
        options.headers.append("Authorization", value);
    };

    if let Some(user) = ilertref.auth_user.clone() {
        if let Some(psw) = ilertref.auth_psw.clone() {
            let basic_string = format!("{}:{}", user.as_str(), psw.as_str());
            let basic_auth_string = format!("Basic {}", BASE64.encode(basic_string.as_str()));
            // base64 output is always a valid header value
            let mut value = HeaderValue::from_str(basic_auth_string.as_str()).unwrap();
            value.set_sensitive(true);
            options.headers.append("Authorization", value);
        }
    };

    Ok(options)
}

/* ### API Implementations ### */

/// Pings a legacy heartbeat alert source. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait HeartbeatApiResource {
    /// `GET /api/heartbeats/{key}`: pings the legacy heartbeat alert source with this integration key.
    ///
    /// For heartbeat monitors, use [`PingApiResource::ping`].
    #[deprecated(since = "5.0.0", note = "please use `PingApiResource.ping` instead")]
    fn heartbeat(&mut self, key: &str) -> Box<&dyn BaseRequestExecutor>;
}

/// Pings a heartbeat monitor. Available on [`ILert::head`](crate::ilert::ILert::head).
pub trait PingApiResource {
    /// `HEAD /api/pings/{key}` on the heartbeat host (`https://beat.ilert.com` by default):
    /// pings the heartbeat monitor with this integration key.
    fn ping(&mut self, key: &str) -> Box<&dyn BaseRequestExecutor>;
}

/// Sends events to an alert source. Available on [`ILert::create`](crate::ilert::ILert::create).
///
/// `api_key` is the integration key of the alert source. Events are processed asynchronously:
/// the API answers `202 Accepted` before the alert exists. An event with the alert key of an open
/// alert goes to that alert; otherwise an `ALERT` event opens a new one.
pub trait EventApiResource {
    /// `POST /api/events`: an event with a summary and an alert key.
    fn event(
        &mut self,
        api_key: &str,
        event_type: ILertEventType,
        summary: Option<String>,
        alert_key: Option<String>,
    ) -> Box<&dyn BaseRequestExecutor>;

    /// `POST /api/events`: an event with all optional fields (details, priority, images, links,
    /// custom details, routing key, severity from 1 to 5, labels and services). Pass `None` for
    /// fields you do not need.
    // Part of the published API; changing the parameters would be a breaking change.
    #[allow(clippy::too_many_arguments)]
    fn event_with_details(
        &mut self,
        api_key: &str,
        event_type: ILertEventType,
        summary: Option<String>,
        alert_key: Option<String>,
        details: Option<String>,
        priority: Option<ILertPriority>,
        images: Option<Vec<EventImage>>,
        links: Option<Vec<EventLink>>,
        custom_details: Option<serde_json::Value>,
        routing_key: Option<String>,
        severity: Option<i32>,
        labels: Option<HashMap<String, String>>,
        services: Option<Vec<EventServiceRef>>,
    ) -> Box<&dyn BaseRequestExecutor>;

    /// `POST /api/events`: a `COMMENT` event that adds comments to the alert with this alert key.
    ///
    /// The ilert events API currently rejects `COMMENT` events with status 400.
    fn event_with_comment(
        &mut self,
        api_key: &str,
        alert_key: Option<String>,
        comments: Option<Vec<EventComment>>,
    ) -> Box<&dyn BaseRequestExecutor>;
}

/* ### USERS ### */

/// Reads users. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait UserGetApiResource {
    /// `GET /api/users`: lists users; use `skip` and `limit` on the builder for paging.
    fn users(&mut self) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/users/{id}`.
    fn user(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/// Searches users. Available on [`ILert::create`](crate::ilert::ILert::create).
pub trait UserPostApiResource {
    /// `POST /api/users/search-email`: finds the user with this email address.
    fn user_search_email(&mut self, email: &str) -> Box<&dyn BaseRequestExecutor>;
}

/* ### SCHEDULES ### */

/// Reads schedules. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait ScheduleGetApiResource {
    /// `GET /api/schedules`.
    fn schedules(&mut self) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/schedules/{id}`.
    fn schedule(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/schedules/{id}/shifts`.
    fn schedule_shifts(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/* ### ESCALATION POLICIES ### */

/// Reads escalation policies. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait EscalationPolicyGetApiResource {
    /// `GET /api/escalation-policies/resolve?routing-key=...`: the escalation policy for a routing key.
    fn escalation_policy_resolve(&mut self, routing_key: &str) -> Box<&dyn BaseRequestExecutor>;
}

/// Changes escalation policies. Available on [`ILert::update`](crate::ilert::ILert::update).
pub trait EscalationPolicyPutApiResource {
    /// `PUT /api/escalation-policies/{id}/levels/{level}`: replaces one escalation level, counted
    /// from 0, with `entity` (JSON as described in the ilert API reference).
    fn escalation_policy_level_raw(
        &mut self,
        id: i64,
        level: i32,
        entity: &serde_json::Value,
    ) -> Box<&dyn BaseRequestExecutor>;
}

/* ### ALERTS ### */

/// Reads alerts. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait AlertGetApiResource {
    /// `GET /api/alerts`: lists alerts; use `skip`, `limit` and `filter` on the builder,
    /// for example `filter("states", "PENDING")`.
    fn alerts(&mut self) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/alerts/{id}`.
    fn alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/// Changes alerts. Available on [`ILert::update`](crate::ilert::ILert::update).
pub trait AlertPutApiResource {
    // alert_raw() leaving alert() open for a typed implementation
    /// `PUT /api/alerts/{id}`: updates the alert with `entity` (JSON). This endpoint is not part
    /// of the [ilert API reference](https://docs.ilert.com/developer-docs/rest-api/api-reference).
    fn alert_raw(&mut self, id: i64, entity: &serde_json::Value) -> Box<&dyn BaseRequestExecutor>;
    /// `PUT /api/alerts/{id}/accept`.
    fn accept_alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
    /// `PUT /api/alerts/{id}/resolve`.
    fn resolve_alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/* ### INCIDENTS ### */

/// Reads incidents. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait IncidentGetApiResource {
    /// `GET /api/incidents`.
    fn incidents(&mut self) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/incidents/{id}`.
    fn incident(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/// Creates incidents. Available on [`ILert::create`](crate::ilert::ILert::create).
pub trait IncidentPostApiResource {
    // incident_raw() leaving incident() open for a typed implementation
    /// `POST /api/incidents`: creates an incident from `entity` (JSON as described in the ilert
    /// API reference).
    fn incident_raw(&mut self, entity: &serde_json::Value) -> Box<&dyn BaseRequestExecutor>;
}

/// Changes incidents. Available on [`ILert::update`](crate::ilert::ILert::update).
pub trait IncidentPutApiResource {
    // incident_raw() leaving incident() open for a typed implementation
    /// `PUT /api/incidents/{id}`: updates the incident with `entity`.
    fn incident_raw(
        &mut self,
        id: i64,
        entity: &serde_json::Value,
    ) -> Box<&dyn BaseRequestExecutor>;
}

/// Deletes incidents. Available on [`ILert::delete`](crate::ilert::ILert::delete).
pub trait IncidentDeleteApiResource {
    /// `DELETE /api/incidents/{id}`. This endpoint is not part of the
    /// [ilert API reference](https://docs.ilert.com/developer-docs/rest-api/api-reference).
    fn incident(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/* ### SERVICES ### */

/// Reads services. Available on [`ILert::get`](crate::ilert::ILert::get).
pub trait ServiceGetApiResource {
    /// `GET /api/services`.
    fn services(&mut self) -> Box<&dyn BaseRequestExecutor>;
    /// `GET /api/services/{id}`.
    fn service(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/// Creates services. Available on [`ILert::create`](crate::ilert::ILert::create).
pub trait ServicePostApiResource {
    // service_raw() leaving service() open for a typed implementation
    /// `POST /api/services`: creates a service from `entity` (JSON as described in the ilert API
    /// reference).
    fn service_raw(&mut self, entity: &serde_json::Value) -> Box<&dyn BaseRequestExecutor>;
}

/// Changes services. Available on [`ILert::update`](crate::ilert::ILert::update).
pub trait ServicePutApiResource {
    // service_raw() leaving service() open for a typed implementation
    /// `PUT /api/services/{id}`: updates the service with `entity`.
    fn service_raw(&mut self, id: i64, entity: &serde_json::Value)
        -> Box<&dyn BaseRequestExecutor>;
}

/// Deletes services. Available on [`ILert::delete`](crate::ilert::ILert::delete).
pub trait ServiceDeleteApiResource {
    /// `DELETE /api/services/{id}`.
    fn service(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor>;
}

/* ### HEAD ### */

/// Builds a `HEAD` request. Created by [`ILert::head`](crate::ilert::ILert::head).
#[derive(Debug, Clone)]
pub struct HeadRequestBuilder<'a> {
    builder: BaseRequestBuilder<'a>,
}

impl<'a> HeadRequestBuilder<'a> {
    /// A new builder; usually created with [`ILert::head`](crate::ilert::ILert::head).
    pub fn new(_ilert: &'a ILert) -> HeadRequestBuilder<'a> {
        HeadRequestBuilder {
            builder: BaseRequestBuilder::new(_ilert),
        }
    }
}

#[async_trait]
impl BaseRequestExecutor for HeadRequestBuilder<'_> {
    async fn execute(&self) -> ILertResult<BaseRequestResult> {
        let options = prepare_generic_request_builder(&self.builder)?;

        if options.url.is_none() {
            return Err(ILertError::new("Failed to build url."));
        }
        let url = options.url.unwrap();

        let mut request_builder = self
            .builder
            ._ilert
            .http_client
            .head(url.as_str())
            .headers(options.headers);

        let response_result = request_builder.send().await;

        let mut response = match response_result {
            Ok(value) => value,
            Err(err) => {
                return Err(ILertError::from_request(err));
            }
        };

        let response_status = response.status();
        let response_headers = response.headers().clone();

        Ok(BaseRequestResult::new(
            url,
            response_status,
            response_headers,
            None,
            None,
        ))
    }
}

impl PingApiResource for HeadRequestBuilder<'_> {
    fn ping(&mut self, key: &str) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/pings/{}", key).as_str());
        self.builder.options.use_hbt_host = true;
        Box::new(self)
    }
}

/* ### GET ### */

/// Builds a `GET` request. Created by [`ILert::get`](crate::ilert::ILert::get).
#[derive(Debug, Clone)]
pub struct GetRequestBuilder<'a> {
    builder: BaseRequestBuilder<'a>,
}

impl<'a> GetRequestBuilder<'a> {
    /// A new builder; usually created with [`ILert::get`](crate::ilert::ILert::get).
    pub fn new(_ilert: &'a ILert) -> GetRequestBuilder<'a> {
        GetRequestBuilder {
            builder: BaseRequestBuilder::new(_ilert),
        }
    }

    /// Skips the first `start_index` results (`start-index` query parameter).
    pub fn skip(mut self, start_index: i64) -> Self {
        self.builder.start_index = Some(start_index);
        self
    }

    /// Returns at most `max_results` results (`max-results` query parameter).
    pub fn limit(mut self, max_results: i32) -> Self {
        self.builder.max_results = Some(max_results);
        self
    }

    /// Adds the query parameter `key=val`, for example `filter("states", "PENDING")`.
    /// Add the same key again to pass several values.
    pub fn filter(mut self, key: &str, val: &str) -> Self {
        self.builder.add_filter(key, val);
        self
    }
}

#[async_trait]
impl BaseRequestExecutor for GetRequestBuilder<'_> {
    async fn execute(&self) -> ILertResult<BaseRequestResult> {
        let options = prepare_generic_request_builder(&self.builder)?;

        if options.url.is_none() {
            return Err(ILertError::new("Failed to build url."));
        }
        let url = options.url.unwrap();

        let mut request_builder = self
            .builder
            ._ilert
            .http_client
            .get(url.as_str())
            .headers(options.headers);

        if let Some(start_index) = self.builder.start_index {
            request_builder = request_builder.query(&[("start-index", start_index)]);
        }

        if let Some(max_results) = self.builder.max_results {
            request_builder = request_builder.query(&[("max-results", max_results)]);
        }

        if let Some(filters) = &self.builder.filters {
            request_builder = request_builder.query(filters);
        }

        let response_result = request_builder.send().await;

        let mut response = match response_result {
            Ok(value) => value,
            Err(err) => {
                return Err(ILertError::from_request(err));
            }
        };

        let response_status = response.status();
        let response_headers = response.headers().clone();

        let body_raw = match response.text().await {
            Ok(value) => Some(value.clone()),
            Err(_) => None,
        };

        let body_json = match body_raw.clone() {
            Some(raw_value) => match response_headers.get("content-type") {
                Some(ct_value) => {
                    if ct_value.eq(&"application/json") {
                        let parsed_json_result = serde_json::from_str(raw_value.as_str());
                        match parsed_json_result {
                            Ok(parsed_json) => Some(parsed_json),
                            Err(err) => {
                                return Err(ILertError::new(err.to_string().as_str()));
                            }
                        }
                    } else {
                        None
                    }
                }
                None => None,
            },
            None => None,
        };

        Ok(BaseRequestResult::new(
            url,
            response_status,
            response_headers,
            body_raw,
            body_json,
        ))
    }
}

impl HeartbeatApiResource for GetRequestBuilder<'_> {
    fn heartbeat(&mut self, key: &str) -> Box<&dyn BaseRequestExecutor> {
        self.builder
            .set_path(format!("/heartbeats/{}", key).as_str());
        Box::new(self)
    }
}

impl UserGetApiResource for GetRequestBuilder<'_> {
    fn users(&mut self) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/users");
        Box::new(self)
    }

    fn user(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/users/{}", id).as_str());
        Box::new(self)
    }
}

impl ScheduleGetApiResource for GetRequestBuilder<'_> {
    fn schedules(&mut self) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/schedules");
        Box::new(self)
    }

    fn schedule(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/schedules/{}", id).as_str());
        Box::new(self)
    }

    fn schedule_shifts(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder
            .set_path(format!("/schedules/{}/shifts", id).as_str());
        Box::new(self)
    }
}

impl AlertGetApiResource for GetRequestBuilder<'_> {
    fn alerts(&mut self) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/alerts");
        Box::new(self)
    }

    fn alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/alerts/{}", id).as_str());
        Box::new(self)
    }
}

impl IncidentGetApiResource for GetRequestBuilder<'_> {
    fn incidents(&mut self) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/incidents");
        Box::new(self)
    }

    fn incident(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/incidents/{}", id).as_str());
        Box::new(self)
    }
}

impl EscalationPolicyGetApiResource for GetRequestBuilder<'_> {
    fn escalation_policy_resolve(&mut self, routing_key: &str) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/escalation-policies/resolve");
        self.builder.add_filter("routing-key", routing_key);
        Box::new(self)
    }
}

impl ServiceGetApiResource for GetRequestBuilder<'_> {
    fn services(&mut self) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/services");
        Box::new(self)
    }

    fn service(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/services/{}", id).as_str());
        Box::new(self)
    }
}

/* ### POST ### */

/// Builds a `POST` request. Created by [`ILert::create`](crate::ilert::ILert::create).
#[derive(Debug, Clone)]
pub struct PostRequestBuilder<'a> {
    /// The shared request state.
    pub builder: BaseRequestBuilder<'a>,
}

impl<'a> PostRequestBuilder<'a> {
    /// A new builder; usually created with [`ILert::create`](crate::ilert::ILert::create).
    /// `body` is ignored: the resource methods set the body.
    pub fn new(_ilert: &'a ILert, body: &str) -> PostRequestBuilder<'a> {
        PostRequestBuilder {
            builder: BaseRequestBuilder::new(_ilert),
        }
    }
}

#[async_trait]
impl BaseRequestExecutor for PostRequestBuilder<'_> {
    async fn execute(&self) -> ILertResult<BaseRequestResult> {
        let options = prepare_generic_request_builder(&self.builder)?;

        if options.url.is_none() {
            return Err(ILertError::new("Failed to build url."));
        }
        let url = options.url.unwrap();

        let mut response_result = self
            .builder
            ._ilert
            .http_client
            .post(url.as_str())
            .headers(options.headers);

        response_result = match options.body {
            Some(value) => response_result.body(value),
            None => response_result,
        };

        let mut response = match response_result.send().await {
            Ok(value) => value,
            Err(err) => {
                return Err(ILertError::from_request(err));
            }
        };

        let response_status = response.status();
        let response_headers = response.headers().clone();

        let body_raw = (response.text().await).ok();

        let body_json = match body_raw.clone() {
            Some(raw_value) => match response_headers.get("content-type") {
                Some(ct_value) => {
                    if ct_value.eq(&"application/json") {
                        let parsed_json_result = serde_json::from_str(raw_value.as_str());
                        match parsed_json_result {
                            Ok(parsed_json) => Some(parsed_json),
                            Err(err) => {
                                return Err(ILertError::new(err.to_string().as_str()));
                            }
                        }
                    } else {
                        None
                    }
                }
                None => None,
            },
            None => None,
        };

        Ok(BaseRequestResult::new(
            url,
            response_status,
            response_headers,
            body_raw,
            body_json,
        ))
    }
}

impl EventApiResource for PostRequestBuilder<'_> {
    fn event(
        &mut self,
        api_key: &str,
        event_type: ILertEventType,
        summary: Option<String>,
        alert_key: Option<String>,
    ) -> Box<&dyn BaseRequestExecutor> {
        let json_body = json!({
            "integrationKey": api_key,
            "eventType": event_type.as_str(),
            "summary": summary,
            "alertKey": alert_key
        });

        if self.builder.options.path.is_none() {
            self.builder.set_path("/events");
        }

        self.builder.set_body(json_body.to_string().as_str());
        Box::new(self)
    }

    fn event_with_details(
        &mut self,
        api_key: &str,
        event_type: ILertEventType,
        summary: Option<String>,
        alert_key: Option<String>,
        details: Option<String>,
        priority: Option<ILertPriority>,
        images: Option<Vec<EventImage>>,
        links: Option<Vec<EventLink>>,
        custom_details: Option<serde_json::Value>,
        routing_key: Option<String>,
        severity: Option<i32>,
        labels: Option<HashMap<String, String>>,
        services: Option<Vec<EventServiceRef>>,
    ) -> Box<&dyn BaseRequestExecutor> {
        let priority = priority.map(|e_val| e_val.as_str().to_string());

        let json_body = json!({
            "integrationKey": api_key,
            "eventType": event_type.as_str(),
            "summary": summary,
            "alertKey": alert_key,
            "details": details,
            "priority": priority,
            "severity": severity,
            "images": images,
            "links": links,
            "customDetails": custom_details,
            "routingKey": routing_key,
            "labels": labels,
            "services": services
        });

        if self.builder.options.path.is_none() {
            self.builder.set_path("/events");
        }

        self.builder.set_body(json_body.to_string().as_str());
        Box::new(self)
    }

    fn event_with_comment(
        &mut self,
        api_key: &str,
        alert_key: Option<String>,
        comments: Option<Vec<EventComment>>,
    ) -> Box<&dyn BaseRequestExecutor> {
        let json_body = json!({
            "integrationKey": api_key,
            "eventType": ILertEventType::COMMENT.as_str(),
            "alertKey": alert_key,
            "comments": comments,
        });

        if self.builder.options.path.is_none() {
            self.builder.set_path("/events");
        }

        self.builder.set_body(json_body.to_string().as_str());
        Box::new(self)
    }
}

impl UserPostApiResource for PostRequestBuilder<'_> {
    fn user_search_email(&mut self, email: &str) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/users/search-email");
        let json_body = json!({
            "email": email
        });
        self.builder.set_body(json_body.to_string().as_str());
        Box::new(self)
    }
}

impl IncidentPostApiResource for PostRequestBuilder<'_> {
    fn incident_raw(&mut self, entity: &Value) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/incidents");
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }
}

impl ServicePostApiResource for PostRequestBuilder<'_> {
    fn service_raw(&mut self, entity: &Value) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path("/services");
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }
}

/* ### PUT ### */

/// Builds a `PUT` request. Created by [`ILert::update`](crate::ilert::ILert::update).
#[derive(Debug, Clone)]
pub struct PutRequestBuilder<'a> {
    builder: BaseRequestBuilder<'a>,
}

impl<'a> PutRequestBuilder<'a> {
    /// A new builder; usually created with [`ILert::update`](crate::ilert::ILert::update).
    /// `body` is ignored: the resource methods set the body.
    pub fn new(_ilert: &'a ILert, body: &str) -> PutRequestBuilder<'a> {
        PutRequestBuilder {
            builder: BaseRequestBuilder::new(_ilert),
        }
    }
}

#[async_trait]
impl BaseRequestExecutor for PutRequestBuilder<'_> {
    async fn execute(&self) -> ILertResult<BaseRequestResult> {
        let options = prepare_generic_request_builder(&self.builder)?;

        if options.url.is_none() {
            return Err(ILertError::new("Failed to build url."));
        }
        let url = options.url.unwrap();

        let mut response_result = self
            .builder
            ._ilert
            .http_client
            .put(url.as_str())
            .headers(options.headers);

        response_result = match options.body {
            Some(value) => response_result.body(value),
            None => response_result,
        };

        let mut response = match response_result.send().await {
            Ok(value) => value,
            Err(err) => {
                return Err(ILertError::from_request(err));
            }
        };

        let response_status = response.status();
        let response_headers = response.headers().clone();

        let body_raw = (response.text().await).ok();

        let body_json = match body_raw.clone() {
            Some(raw_value) => match response_headers.get("content-type") {
                Some(ct_value) => {
                    if ct_value.eq(&"application/json") {
                        let parsed_json_result = serde_json::from_str(raw_value.as_str());
                        match parsed_json_result {
                            Ok(parsed_json) => Some(parsed_json),
                            Err(err) => {
                                return Err(ILertError::new(err.to_string().as_str()));
                            }
                        }
                    } else {
                        None
                    }
                }
                None => None,
            },
            None => None,
        };

        Ok(BaseRequestResult::new(
            url,
            response_status,
            response_headers,
            body_raw,
            body_json,
        ))
    }
}

impl AlertPutApiResource for PutRequestBuilder<'_> {
    fn alert_raw(&mut self, id: i64, entity: &Value) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/alerts/{}", id).as_str());
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }

    fn accept_alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder
            .set_path(format!("/alerts/{}/accept", id).as_str());
        Box::new(self)
    }

    fn resolve_alert(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder
            .set_path(format!("/alerts/{}/resolve", id).as_str());
        Box::new(self)
    }
}

impl EscalationPolicyPutApiResource for PutRequestBuilder<'_> {
    fn escalation_policy_level_raw(
        &mut self,
        id: i64,
        level: i32,
        entity: &serde_json::Value,
    ) -> Box<&dyn BaseRequestExecutor> {
        self.builder
            .set_path(format!("/escalation-policies/{}/levels/{}", id, level).as_str());
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }
}

impl IncidentPutApiResource for PutRequestBuilder<'_> {
    fn incident_raw(&mut self, id: i64, entity: &Value) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/incidents/{}", id).as_str());
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }
}

impl ServicePutApiResource for PutRequestBuilder<'_> {
    fn service_raw(&mut self, id: i64, entity: &Value) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/services/{}", id).as_str());
        self.builder.set_body(entity.to_string().as_str());
        Box::new(self)
    }
}

/* ### DELETE ### */

/// Builds a `DELETE` request. Created by [`ILert::delete`](crate::ilert::ILert::delete).
#[derive(Debug, Clone)]
pub struct DeleteRequestBuilder<'a> {
    builder: BaseRequestBuilder<'a>,
}

impl<'a> DeleteRequestBuilder<'a> {
    /// A new builder; usually created with [`ILert::delete`](crate::ilert::ILert::delete).
    pub fn new(_ilert: &'a ILert) -> DeleteRequestBuilder<'a> {
        DeleteRequestBuilder {
            builder: BaseRequestBuilder::new(_ilert),
        }
    }
}

#[async_trait]
impl BaseRequestExecutor for DeleteRequestBuilder<'_> {
    async fn execute(&self) -> ILertResult<BaseRequestResult> {
        let options = prepare_generic_request_builder(&self.builder)?;

        if options.url.is_none() {
            return Err(ILertError::new("Failed to build url."));
        }
        let url = options.url.unwrap();

        let response_result = self
            .builder
            ._ilert
            .http_client
            .delete(url.as_str())
            .headers(options.headers)
            .send()
            .await;

        let mut response = match response_result {
            Ok(value) => value,
            Err(err) => {
                return Err(ILertError::from_request(err));
            }
        };

        let response_status = response.status();
        let response_headers = response.headers().clone();

        let body_raw = match response.text().await {
            Ok(value) => Some(value.clone()),
            Err(_) => None,
        };

        let body_json = match body_raw.clone() {
            Some(raw_value) => match response_headers.get("content-type") {
                Some(ct_value) => {
                    if ct_value.eq(&"application/json") {
                        let parsed_json_result = serde_json::from_str(raw_value.as_str());
                        match parsed_json_result {
                            Ok(parsed_json) => Some(parsed_json),
                            Err(err) => {
                                return Err(ILertError::new(err.to_string().as_str()));
                            }
                        }
                    } else {
                        None
                    }
                }
                None => None,
            },
            None => None,
        };

        Ok(BaseRequestResult::new(
            url,
            response_status,
            response_headers,
            body_raw,
            body_json,
        ))
    }
}

impl IncidentDeleteApiResource for DeleteRequestBuilder<'_> {
    fn incident(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/incidents/{}", id).as_str());
        Box::new(self)
    }
}

impl ServiceDeleteApiResource for DeleteRequestBuilder<'_> {
    fn service(&mut self, id: i64) -> Box<&dyn BaseRequestExecutor> {
        self.builder.set_path(format!("/services/{}", id).as_str());
        Box::new(self)
    }
}
