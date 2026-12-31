//! Where the files are that taking an ask back off Bindery deletes: those of every book it
//! deletes, the books of each author it deletes with them included.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_ports::service::{BookUnit, Failure};

use super::reference::Reference;
use super::removing::{leaves, named, sole};
use super::wire::{Book, Page};
use super::{standing, words, Bindery, BOOKS, HELD_PAGE, THE_BOOKS};

/// Said where Bindery holds a file of a book and does not say which.
const UNSAID: &str = "it holds a book here and does not say where its files are";

/// The books a removal deletes, by Bindery's id for each.
type Going = BTreeMap<i64, Book>;

pub(super) async fn files(
    bindery: &Bindery,
    unit: BookUnit,
    asked: &str,
) -> Result<Vec<String>, Failure> {
    let Some(reference) = Reference::read(asked, words(unit)) else {
        return Ok(Vec::new());
    };
    let going = match unit {
        BookUnit::Book => book(bindery, &reference).await?,
        BookUnit::Author => author(bindery, &reference).await?,
        BookUnit::Series => series(bindery, &reference).await?,
    };
    let mut tracked = Vec::new();
    for (id, book) in &going {
        if !(book.here() || book.filed()) {
            continue;
        }
        let paths = bindery.held_book(*id).await?.tracked;
        if paths.is_empty() {
            return Err(bindery.endpoint.refused_itself(UNSAID));
        }
        tracked.extend(paths.into_iter().map(|one| (*id, one.path)));
    }
    standing::going(bindery, &tracked).await
}

async fn book(bindery: &Bindery, reference: &Reference) -> Result<Going, Failure> {
    let Some(held) = sole(bindery.library_books(reference).await?, |one| one.id) else {
        return Ok(Going::new());
    };
    let by = BTreeSet::from([held.author_id]);
    with_authors(bindery, Going::from([(held.id, held)]), by, None).await
}

async fn author(bindery: &Bindery, reference: &Reference) -> Result<Going, Failure> {
    let matching = bindery
        .library_authors(&reference.id, reference.word(0))
        .await?;
    match sole(matching, |one| one.id) {
        Some(held) => every_book_of(bindery, held.id).await,
        None => Ok(Going::new()),
    }
}

async fn series(bindery: &Bindery, reference: &Reference) -> Result<Going, Failure> {
    let Some(held) = sole(named(bindery, reference).await?, |one| one.id) else {
        return Ok(Going::new());
    };
    let going: Going = held
        .held()
        .filter(|book| book.id > 0)
        .map(|book| (book.id, book.clone()))
        .collect();
    let by = going.values().map(|book| book.author_id).collect();
    with_authors(bindery, going, by, Some(held.id)).await
}

/// `going`, and every book of each author of `by` that is removed with them.
async fn with_authors(
    bindery: &Bindery,
    mut going: Going,
    by: BTreeSet<i64>,
    series: Option<i64>,
) -> Result<Going, Failure> {
    let asked: BTreeSet<i64> = going.keys().copied().collect();
    for author in by.into_iter().filter(|author| *author > 0) {
        if leaves(&bindery.held_author(author).await?, series, &asked) {
            going.extend(every_book_of(bindery, author).await?);
        }
    }
    Ok(going)
}

/// Every book Bindery deletes with the author `by`, those it leaves out of its lists
/// included.
async fn every_book_of(bindery: &Bindery, by: i64) -> Result<Going, Failure> {
    let mut every = Going::new();
    let mut offset = 0;
    loop {
        let query = form_encoded(&[
            ("authorId", by.to_string().as_str()),
            ("includeExcluded", "true"),
            ("limit", HELD_PAGE.to_string().as_str()),
            ("offset", offset.to_string().as_str()),
        ]);
        let page: Page<Book> = bindery.read(&format!("{BOOKS}?{query}"), THE_BOOKS).await?;
        let count = page.items.len();
        every.extend(page.items.into_iter().map(|one| (one.id, one)));
        if count < HELD_PAGE {
            return Ok(every);
        }
        offset += count;
    }
}
