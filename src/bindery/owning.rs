//! Who holds Bindery's first account, and claiming it: the administrator lemonfiber
//! minted, made by Bindery's first-run setup while nobody has made one. An account Bindery
//! refused is not signed in with again while Bindery counts the refusal.

use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_adapter_kit::credential::Account as Administrator;
use lemonfiber_adapter_kit::signing::{CountedBy, Judged, Limits};
use lemonfiber_ports::http::{Method, Request, Response};
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership, Unheld};
use serde::Deserialize;

use super::{unsupported, Bindery, API};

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

/// What Bindery answers a sign-in with an account it does not take.
const REFUSED: u16 = 401;

/// What Bindery answers a sign-in where it takes no password.
const PASSWORDS_OFF: u16 = 403;

/// What Bindery answers every sign-in while it shuts out whoever asks.
const SHUT_OUT: u16 = 429;

/// How long Bindery counts a wrong sign-in, and shuts out whoever made too many.
const COUNTED: Duration = Duration::from_secs(900);

/// When Bindery shuts out whoever signs in wrongly.
pub(super) const LIMITS: Limits = Limits {
    shuts_out_at: 5,
    counted_by: CountedBy::WhoeverAsks,
    counts_for: Some(COUNTED),
    forgets_once_taken: false,
    at_once: 1,
    shut_for: COUNTED,
    rates: &[],
};

const NO_ADMINISTRATOR: &str =
    "this adapter could not read its administrator for Bindery in upstream.json";

pub(super) const CLAIMED_WITH_OWN_SECRET: &str =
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

/// What Bindery's answer to a sign-in says of the account it was made with.
fn judged(answer: &Result<Response, Failure>) -> Judged {
    match answer {
        Ok(response) if response.is_success() => Judged::Taken,
        Ok(response) if response.status == REFUSED => Judged::Refused,
        Ok(response) if response.status == SHUT_OUT => Judged::Shut,
        Ok(_) => Judged::Nothing,
        Err(_) => Judged::Away,
    }
}

/// `account` as Bindery takes it, to sign in or to be set up.
fn presented(account: &Administrator) -> String {
    serde_json::json!({
        "username": account.username,
        "password": account.password,
    })
    .to_string()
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
    fn administrator(&self) -> Result<Administrator, Failure> {
        self.account
            .account()
            .map_err(|_| self.endpoint.refused_itself(NO_ADMINISTRATOR))
    }

    /// What Bindery answers a sign-in with `account`, or why it was not made.
    async fn signed_in(&self, account: &Administrator) -> Result<Response, Failure> {
        let request = self.keyed(Method::Post, LOGIN, Some(presented(account)))?;
        self.signing
            .presenting(
                &[&account.username, &account.password],
                self.endpoint.hand(&request),
                judged,
            )
            .await
            .unwrap_or_else(|held| Err(self.endpoint.held(held)))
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
            .hand(&Request {
                method: Method::Get,
                url: self.endpoint.url(&format!("{API}{path}")),
                headers: vec![(COOKIE.to_owned(), format!("{SESSION}={session}"))],
                body: None,
                pinned: None,
                deadline: None,
            })
            .await?;
        self.endpoint.decode(&response, what)
    }

    /// `Ours` where the account whose session `signed_in` opened administers Bindery and
    /// Bindery answers to the key this adapter holds, and `Theirs` where it administers
    /// nothing. Another key is a refusal that asks for it, since every other call presents
    /// the key.
    async fn held_by(&self, signed_in: &Response) -> Result<Owner, Failure> {
        let session = session_in(signed_in).ok_or_else(|| {
            self.endpoint
                .refused_itself("Bindery signed the administrator in and opened no session")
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
                .refused_itself("Bindery did not say whose session it opened"));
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
        if configured.api_key != self.key()? {
            return Err(self.endpoint.refused_itself(OTHER_KEY));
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
        let response = match self.signed_in(&self.administrator()?).await {
            Err(Failure::Remembered { .. }) => return Ok(Owner::Theirs),
            answered => answered?,
        };
        match response.status {
            REFUSED => Ok(Owner::Theirs),
            PASSWORDS_OFF => Err(self.endpoint.refused_itself(NO_PASSWORDS)),
            _ if response.is_success() => self.held_by(&response).await,
            _ => Err(self.endpoint.refusal(&response)),
        }
    }

    async fn claim(&self) -> Result<Claim, Failure> {
        let held = self.owner().await?;
        if held != Owner::Open {
            return Ok(Claim::Held(held));
        }
        let account = self.administrator()?;
        let response = self
            .endpoint
            .hand(&self.keyed(Method::Post, SETUP, Some(presented(&account)))?)
            .await?;
        match response.status {
            SETUP_COMPLETE => self.owner().await.map(Claim::Held),
            _ if response.is_success() => {
                self.signing.given(&[&account.username, &account.password]);
                Ok(Claim::Held(Owner::Ours))
            }
            _ => Err(self.endpoint.refusal(&response)),
        }
    }

    async fn claimed_by(&self) -> Result<Option<String>, Failure> {
        Err(unsupported(CLAIMED_WITH_OWN_SECRET))
    }

    async fn opt_out(&self) -> Result<Vec<Unheld>, Failure> {
        Err(unsupported(CLAIMED_WITH_OWN_SECRET))
    }
}
