//! What this adapter says it is, and the kit that serves its contracts.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release};
use lemonfiber_contract::capabilities::{books, indexer, library, owner};

use crate::bindery::Bindery;

/// Where Bindery answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://bindery:8787";

/// The part of `upstream.json` holding the key Bindery answers its API to.
pub const API_KEY: &str = "api_key";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Bindery";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// The minor of `indexer.pull` it answers up to: the one `pull` is declared from.
pub const PULL_MINOR: u32 = 1;

/// The minor of `library.curate` it answers up to: the one `forget_download_client` is declared from.
pub const LIBRARY_MINOR: u32 = 5;

/// The minor of `books.curate` it answers up to: the one a candidate says from whether it is approximate.
pub const BOOKS_MINOR: u32 = 2;

/// What this adapter says it is: the contracts it speaks and the release it supports.
#[must_use]
pub fn about() -> About {
    About {
        speaks: vec![
            lemonfiber_contract::spoken(owner::claim::CAPABILITY, owner::claim::MAJOR),
            lemonfiber_contract::spoken_at(
                indexer::pull::CAPABILITY,
                indexer::pull::MAJOR,
                PULL_MINOR,
            ),
            lemonfiber_contract::spoken_at(
                library::curate::CAPABILITY,
                library::curate::MAJOR,
                LIBRARY_MINOR,
            ),
            lemonfiber_contract::spoken_at(
                books::curate::CAPABILITY,
                books::curate::MAJOR,
                BOOKS_MINOR,
            ),
        ],
        upstream: UPSTREAM.to_owned(),
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// The contracts, served from `bindery` under `key`, ready while Bindery answers.
#[must_use]
pub fn kit(key: String, bindery: Arc<Bindery>) -> Kit {
    let asked = Arc::clone(&bindery);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, about())
        .ready_when(ready)
        .serving(owner::claim::served(Arc::clone(&bindery)))
        .serving(indexer::pull::served(Arc::clone(&bindery)))
        .serving(library::curate::served(Arc::clone(&bindery)))
        .serving(books::curate::served(bindery))
}

#[cfg(test)]
mod tests;
