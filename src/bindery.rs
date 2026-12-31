//! Bindery, the book curator, asked through its own API with the key lemonfiber wrote for
//! this adapter.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_adapter_kit::credential::{AccountHolding, Holding};
use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_adapter_kit::guarding::own;
use lemonfiber_adapter_kit::signing::Signing;
use lemonfiber_ports::http::{Http, Method, Request, Response, JSON};
use lemonfiber_ports::service::{CuratorId, Failure};

mod collecting;
mod curating;
mod fulfilling;
pub(crate) mod offering;
mod owning;
mod pulling;
mod queued;
mod tracing;

/// What every failure is blamed on.
pub const SERVICE: &str = "bindery";

const API: &str = "/api/v1";

const HEALTH: &str = "/api/v1/health";

const KEY_HEADER: &str = "X-Api-Key";

const CONTENT_TYPE: &str = "Content-Type";

const NO_KEY: &str = "this adapter could not read its key for Bindery in upstream.json";

const NOT_ASSIGNED: &str = "that is not an id Bindery assigns";

/// A client for one Bindery, presenting the key `held` supplies on every call, and
/// claiming it for the administrator `account` supplies.
pub struct Bindery {
    endpoint: Endpoint,
    held: Arc<dyn Holding>,
    account: Arc<dyn AccountHolding>,
    signing: Signing,
}

impl Bindery {
    /// The Bindery reached at `base` over `http`, asked with the key `held` supplies and
    /// claimed for the administrator `account` supplies.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        base: impl Into<String>,
        held: Arc<dyn Holding>,
        account: Arc<dyn AccountHolding>,
    ) -> Self {
        Self {
            endpoint: Endpoint::new(http, base, SERVICE),
            held,
            account,
            signing: Signing::new(owning::LIMITS),
        }
    }

    /// Whether Bindery says it is healthy, which it says to anybody. One that does not answer
    /// may have started again since and forgotten which sign-ins it refused.
    pub async fn answers(&self) -> bool {
        let request = Request {
            method: Method::Get,
            url: self.endpoint.url(HEALTH),
            headers: Vec::new(),
            body: None,
            pinned: None,
            deadline: None,
        };
        let answered = self.endpoint.send(&request).await;
        if answered.is_err() {
            self.signing.away();
        }
        answered.is_ok_and(|response| response.is_success())
    }

    /// The key this adapter holds for Bindery.
    fn key(&self) -> Result<String, Failure> {
        self.held
            .key()
            .map_err(|_| self.endpoint.refused_itself(NO_KEY))
    }

    fn keyed(&self, method: Method, path: &str, body: Option<String>) -> Result<Request, Failure> {
        let key = self.key()?;
        let mut headers = vec![(KEY_HEADER.to_owned(), key)];
        if body.is_some() {
            headers.push((CONTENT_TYPE.to_owned(), JSON.to_owned()));
        }
        Ok(Request {
            method,
            url: self.endpoint.url(&format!("{API}{path}")),
            headers,
            body,
            pinned: None,
            deadline: None,
        })
    }

    async fn read<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        what: &str,
    ) -> Result<T, Failure> {
        let response = self
            .endpoint
            .send(&self.keyed(Method::Get, path, None)?)
            .await?;
        self.endpoint.decode(&response, what)
    }

    async fn answered(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
    ) -> Result<Response, Failure> {
        self.endpoint.send(&self.keyed(method, path, body)?).await
    }

    async fn answered_within(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
        within: Duration,
    ) -> Result<Response, Failure> {
        let request = Request {
            deadline: Some(within),
            ..self.keyed(method, path, body)?
        };
        self.endpoint.send(&request).await
    }

    async fn written<T: serde::de::DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: &serde_json::Value,
        what: &str,
    ) -> Result<T, Failure> {
        let response = self.answered(method, path, Some(body.to_string())).await?;
        self.endpoint.expect_success(&response)?;
        self.endpoint.decode(&response, what)
    }

    async fn done(&self, method: Method, path: &str, body: Option<String>) -> Result<(), Failure> {
        let response = self.endpoint.send(&self.keyed(method, path, body)?).await?;
        self.endpoint.expect_success(&response)
    }

    fn assigned(&self, id: &str) -> Result<u64, Failure> {
        id.parse::<u64>()
            .ok()
            .filter(|numeric| *numeric > 0)
            .ok_or_else(|| self.endpoint.refused_itself(NOT_ASSIGNED))
    }

    /// Bindery's own integer id, as a curator's id it answered names it.
    fn own(&self, id: &CuratorId) -> Result<i64, Failure> {
        id.as_str()
            .parse::<i64>()
            .map_err(|_| self.endpoint.refused_itself(NOT_ASSIGNED))
    }
}

/// What Bindery cannot do, answered as an operation it does not offer.
fn unsupported(detail: &'static str) -> Failure {
    Failure::Unsupported {
        service: SERVICE.to_owned(),
        detail: own(detail),
        behind: None,
    }
}

#[cfg(test)]
mod tests;
