//! What this adapter says it is, and the kit that serves its contracts.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release, Statement};
use lemonfiber_contract::capabilities::{books, indexer, library, owner};

use crate::bindery::offering::SPEAKS;
use crate::bindery::Bindery;

/// Where Bindery answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://bindery:8787";

/// The part of `upstream.json` holding the key Bindery answers its API to.
pub const API_KEY: &str = "api_key";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Bindery";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// What this adapter states of itself: what it speaks and offers, and the release it supports.
fn statement() -> Statement {
    Statement {
        speaks: SPEAKS,
        upstream: UPSTREAM,
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// What this adapter says it is.
#[must_use]
pub fn about() -> About {
    statement().about()
}

/// The contracts, served from `bindery` under `key`, ready while Bindery answers.
#[must_use]
pub fn kit(key: String, bindery: Arc<Bindery>) -> Kit {
    let asked = Arc::clone(&bindery);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, statement())
        .ready_when(ready)
        .serving(owner::claim::served(Arc::clone(&bindery)))
        .serving(indexer::pull::served(Arc::clone(&bindery)))
        .serving(library::curate::served(Arc::clone(&bindery)))
        .serving(books::curate::served(bindery))
}

#[cfg(test)]
mod tests;
