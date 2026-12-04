//! The API client.

use log::debug;
use reqwest::header;
use reqwest::redirect::Policy;
use reqwest::ClientBuilder;
use std::time::Duration;

use crate::ilert_builders::{
    DeleteRequestBuilder, GetRequestBuilder, HeadRequestBuilder, PostRequestBuilder,
    PutRequestBuilder,
};
use crate::ilert_error::{ILertError, ILertResult};
use reqwest::header::{HeaderMap, HeaderValue};
use std::error::Error;
use std::fmt;

/// The URL without the integration key that heartbeat paths and custom event paths
/// (`/v1/events/<type>/<key>`) end with, for log lines and error messages.
pub(crate) fn redact_key(url: &str) -> String {
    for marker in ["/heartbeats/", "/pings/", "/events/"] {
        if let Some(index) = url.find(marker) {
            return format!("{}{}<redacted>", &url[..index], marker);
        }
    }
    url.to_string()
}

/// The ilert API client.
///
/// Create it with [`ILert::new`] or [`ILert::new_with_opts`], authenticate with
/// [`ILert::auth_via_token`], then start a request with [`get`](ILert::get),
/// [`create`](ILert::create), [`update`](ILert::update), [`delete`](ILert::delete) or
/// [`head`](ILert::head), pick the resource from a trait in [`ilert_builders`](crate::ilert_builders),
/// and send it with `.execute().await`.
///
/// The `Debug` output does not contain the API key or the password.
#[derive(Clone)]
pub struct ILert {
    host: String,
    hbt_host: String,
    api_ep: String,
    /// The API key set by [`auth_via_token`](ILert::auth_via_token).
    pub api_token: Option<String>,
    /// The user name set by [`auth_via_user`](ILert::auth_via_user).
    pub auth_user: Option<String>,
    /// The password set by [`auth_via_user`](ILert::auth_via_user).
    pub auth_psw: Option<String>,
    /// The underlying HTTP client.
    pub http_client: reqwest::Client,
}

impl fmt::Debug for ILert {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ILert")
            .field("host", &self.host)
            .field("hbt_host", &self.hbt_host)
            .field("api_ep", &self.api_ep)
            .field("api_token", &self.api_token.as_ref().map(|_| "<redacted>"))
            .field("auth_user", &self.auth_user)
            .field("auth_psw", &self.auth_psw.as_ref().map(|_| "<redacted>"))
            .field("http_client", &self.http_client)
            .finish()
    }
}

impl ILert {
    /// A client with the defaults: the API at `https://api.ilert.com`, heartbeat pings to
    /// `https://beat.ilert.com`, and a 25-second timeout.
    pub fn new() -> ILertResult<ILert> {
        ILert::new_with_opts(None, None, None, None)
    }

    /// A client with other settings; `None` keeps the default.
    ///
    /// - `host`: base URL of the API (default `https://api.ilert.com`).
    /// - `hbt_host`: base URL for heartbeat monitor pings (default `https://beat.ilert.com`).
    /// - `timeout_sec`: request timeout in seconds (default 25).
    /// - `caller_agent`: prepended to the `User-Agent` header, for example `my-tool/1.0`.
    ///
    /// Returns `Err` if `caller_agent` contains characters that are not allowed in an HTTP header,
    /// such as line breaks.
    pub fn new_with_opts(
        host: Option<&str>,
        hbt_host: Option<&str>,
        timeout_sec: Option<u64>,
        caller_agent: Option<&str>,
    ) -> ILertResult<ILert> {
        let headers = ILert::get_default_headers(caller_agent)?;
        let http_client_result = ILert::get_http_client(timeout_sec.unwrap_or(25), headers);
        match http_client_result {
            Err(err) => Err(ILertError::new(err.to_string().as_str())),
            Ok(http_client) => Ok(ILert {
                host: host.unwrap_or("https://api.ilert.com").to_string(),
                hbt_host: hbt_host.unwrap_or("https://beat.ilert.com").to_string(),
                api_ep: "/api".to_string(),
                api_token: None,
                auth_user: None,
                auth_psw: None,
                http_client,
            }),
        }
    }

    fn get_default_headers(caller_agent: Option<&str>) -> ILertResult<HeaderMap> {
        let mut headers = HeaderMap::new();
        let ua = match caller_agent {
            Some(caller) => format!("{} ilert-rust/{}", caller, env!("CARGO_PKG_VERSION")),
            None => format!("ilert-rust/{}", env!("CARGO_PKG_VERSION")),
        };
        let ua = HeaderValue::from_str(&ua).map_err(|_| {
            ILertError::new(
                "caller_agent contains characters that are not allowed in an HTTP header.",
            )
        })?;
        headers.append("User-Agent", ua);
        headers.append("Accept", HeaderValue::from_str("application/json").unwrap());
        headers.append(
            "Content-Type",
            HeaderValue::from_str("application/json").unwrap(),
        );
        Ok(headers)
    }

    fn get_http_client(timeout_sec: u64, headers: HeaderMap) -> reqwest::Result<reqwest::Client> {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_sec))
            .redirect(Policy::none())
            .default_headers(headers)
            .build()
    }

    /// Authenticates with an ilert API key, sent as `Authorization: Bearer <api_token>`.
    ///
    /// Pass the key without the `Bearer ` prefix that the value copied from ilert starts with;
    /// with the prefix, ilert answers 403. A key with characters that are not allowed in an
    /// HTTP header makes `execute()` return `Err`.
    pub fn auth_via_token(&mut self, api_token: &str) -> ILertResult<&mut ILert> {
        self.api_token = Some(api_token.to_string());
        Ok(self)
    }

    /// Authenticates with a user name and password (legacy Basic authentication).
    pub fn auth_via_user(&mut self, auth_user: &str, auth_psw: &str) -> ILertResult<&mut ILert> {
        self.auth_user = Some(auth_user.to_string());
        self.auth_psw = Some(auth_psw.to_string());
        Ok(self)
    }

    /// The full API URL for `path`, for example `/alerts`.
    pub fn build_url(&self, path: &str) -> String {
        let url = format!("{}{}{}", self.host.as_str(), self.api_ep.as_str(), path);
        debug!("{}", redact_key(&url));
        url
    }

    /// The full heartbeat URL for `path`, for example `/pings/<key>`.
    pub fn build_hbt_url(&self, path: &str) -> String {
        let url = format!("{}{}{}", self.hbt_host.as_str(), self.api_ep.as_str(), path);
        debug!("{}", redact_key(&url));
        url
    }

    /// Starts a `HEAD` request, used to ping heartbeat monitors.
    pub fn head(&self) -> HeadRequestBuilder<'_> {
        HeadRequestBuilder::new(self)
    }

    /// Starts a `GET` request.
    pub fn get(&self) -> GetRequestBuilder<'_> {
        GetRequestBuilder::new(self)
    }

    /// Starts a `POST` request. Use [`create`](ILert::create) instead.
    #[deprecated(since = "3.0.0", note = "please use `create()` instead")]
    pub fn post(&self) -> PostRequestBuilder<'_> {
        PostRequestBuilder::new(self, "{}")
    }

    /// Starts a `POST` request, for example to send an event.
    pub fn create(&self) -> PostRequestBuilder<'_> {
        PostRequestBuilder::new(self, "{}")
    }

    /// Starts a `PUT` request.
    pub fn update(&self) -> PutRequestBuilder<'_> {
        PutRequestBuilder::new(self, "{}")
    }

    /// Starts a `DELETE` request.
    pub fn delete(&self) -> DeleteRequestBuilder<'_> {
        DeleteRequestBuilder::new(self)
    }
}
