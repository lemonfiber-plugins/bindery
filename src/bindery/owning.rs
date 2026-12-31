//! Who holds Bindery's first account, and claiming it: the administrator lemonfiber
//! minted, made by Bindery's first-run setup while nobody has made one.

use async_trait::async_trait;
use lemonfiber_ports::http::{Method, Request, Response};
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership, Unheld};
use serde::Deserialize;

use super::{unsupported, Bindery, API, NO_KEY};

const STATUS: &str = "/auth/status";

const CONFIG: &str = "/auth/config";

const SETUP: &str = "/auth/setup";

const LOGIN: &str = "/auth/login";

const SET_COOKIE: &str = "set-cookie";

const COOKIE: &str = "Cookie";

const SESSION: &str = "bindery_session";

/// The role of an account that administers Bindery.
const ADMINISTRATOR: &str = "admin";

const NO_PASSWORDS: &str = "Bindery takes no sign-in with a password";

const OTHER_KEY: &str = "Bindery signs this administrator in and answers its API to another key than the one this adapter holds: give it the key Bindery shows among its settings";

const SETUP_COMPLETE: u16 = 409;

const NO_ADMINISTRATOR: &str = "this adapter holds no administrator for Bindery";

const CLAIMED_WITH_OWN_SECRET: &str =
    "Bindery is claimed with the administrator lemonfiber minted, which no outside service names";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    setup_required: bool,
}

/// The account a session is held by, as Bindery describes it: no name where it says who
/// may ask without saying whose session it is.
#[derive(Deserialize)]
struct Account {
    #[serde(default)]
    username: String,
    #[serde(default)]
    role: String,
}

/// How Bindery is asked, as it tells an administrator.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Configured {
    api_key: String,
}

/// The session `response` sets, where it sets one that is not empty.
fn session_in(response: &Response) -> Option<&str> {
    response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(SET_COOKIE))
        .filter_map(|(_, cookie)| cookie.split(';').next()?.trim().split_once('='))
        .find(|(name, value)| *name == SESSION && !value.is_empty())
        .map(|(_, value)| value)
}

impl Bindery {
    fn administrator(&self) -> Result<String, Failure> {
        let account = self
            .account
            .account()
            .map_err(|why| self.endpoint.refused(&format!("{NO_ADMINISTRATOR}: {why}")))?;
        Ok(serde_json::json!({
            "username": account.username,
            "password": account.password,
        })
        .to_string())
    }

    /// What `response` amounts to, by its status alone: it answers a request that carried
    /// the account, which what it says may repeat.
    fn unsaid(&self, response: &Response) -> Failure {
        self.endpoint.refusal(&Response {
            status: response.status,
            headers: Vec::new(),
            body: String::new(),
        })
    }

    /// What Bindery answers at `path` on `session` alone, since the key answers as an
    /// administrator whoever signed in.
    async fn on_session<T: serde::de::DeserializeOwned>(
        &self,
        session: &str,
        path: &str,
        what: &str,
    ) -> Result<T, Failure> {
        let response = self
            .endpoint
            .send(&Request {
                method: Method::Get,
                url: self.endpoint.url(&format!("{API}{path}")),
                headers: vec![(COOKIE.to_owned(), format!("{SESSION}={session}"))],
                body: None,
                pinned: None,
                deadline: None,
            })
            .await?;
        if !response.is_success() {
            return Err(self.unsaid(&response));
        }
        self.endpoint.decode(&response, what)
    }

    /// `Ours` where the account whose session `signed_in` opened administers Bindery and
    /// Bindery answers to the key this adapter holds, and `Theirs` where it administers
    /// nothing. Another key is a refusal that asks for it, since every other call presents
    /// the key.
    async fn held_by(&self, signed_in: &Response) -> Result<Owner, Failure> {
        let session = session_in(signed_in).ok_or_else(|| {
            self.endpoint
                .refused("Bindery signed the administrator in and opened no session")
        })?;
        let account: Account = self
            .on_session(
                session,
                STATUS,
                "the account Bindery signed in could not be read",
            )
            .await?;
        if account.username.is_empty() {
            return Err(self
                .endpoint
                .refused("Bindery did not say whose session it opened"));
        }
        if account.role != ADMINISTRATOR {
            return Ok(Owner::Theirs);
        }
        let configured: Configured = self
            .on_session(
                session,
                CONFIG,
                "the key Bindery answers its API to could not be read",
            )
            .await?;
        let held = self
            .held
            .key()
            .map_err(|why| self.endpoint.refused(&format!("{NO_KEY}: {why}")))?;
        if configured.api_key != held {
            return Err(self.endpoint.refused(OTHER_KEY));
        }
        Ok(Owner::Ours)
    }
}

#[async_trait]
impl Ownership for Bindery {
    async fn owner(&self) -> Result<Owner, Failure> {
        let status: Status = self
            .read(
                STATUS,
                "whether Bindery has its first account could not be read",
            )
            .await?;
        if status.setup_required {
            return Ok(Owner::Open);
        }
        let response = self
            .endpoint
            .send(&self.keyed(Method::Post, LOGIN, Some(self.administrator()?))?)
            .await?;
        match response.status {
            401 => Ok(Owner::Theirs),
            403 => Err(self.endpoint.refused(NO_PASSWORDS)),
            _ if response.is_success() => self.held_by(&response).await,
            _ => Err(self.unsaid(&response)),
        }
    }

    async fn claim(&self) -> Result<Claim, Failure> {
        let held = self.owner().await?;
        if held != Owner::Open {
            return Ok(Claim::Held(held));
        }
        let response = self
            .endpoint
            .send(&self.keyed(Method::Post, SETUP, Some(self.administrator()?))?)
            .await?;
        match response.status {
            SETUP_COMPLETE => self.owner().await.map(Claim::Held),
            _ if response.is_success() => Ok(Claim::Held(Owner::Ours)),
            _ => Err(self.unsaid(&response)),
        }
    }

    async fn claimed_by(&self) -> Result<Option<String>, Failure> {
        Err(unsupported(CLAIMED_WITH_OWN_SECRET))
    }

    async fn opt_out(&self) -> Result<Vec<Unheld>, Failure> {
        Err(unsupported(CLAIMED_WITH_OWN_SECRET))
    }
}
