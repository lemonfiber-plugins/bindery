//! What this adapter offers of each contract it speaks: every operation but those Bindery never
//! does, each named with why.

use lemonfiber_contract::capabilities::{books, indexer, library, owner};
use lemonfiber_contract::{Named, Reasoned, Spoken};

use super::curating::{BOOKS_ALONE, NOT_RECOUNTED, NO_FORMATS, NO_HARDLINKS, NO_MUSIC, NO_RECORDS};
use super::owning::CLAIMED_WITH_OWN_SECRET;

/// The minor of `indexer.pull` it knows every operation and field up to.
const PULL_MINOR: u32 = 1;

/// The minor of `library.curate` it knows every operation and field up to.
const LIBRARY_MINOR: u32 = 9;

/// The minor of `books.curate` it knows every operation and field up to.
const BOOKS_MINOR: u32 = 3;

/// The minor of `owner.claim` it knows every operation and field up to.
const OWNER_MINOR: u32 = 2;

/// Each operation of `owner.claim` Bindery never does.
const NOT_CLAIMED: &[Reasoned] = &[
    never(owner::claim::claimed_by::OPERATION, CLAIMED_WITH_OWN_SECRET),
    never(owner::claim::opt_out::OPERATION, CLAIMED_WITH_OWN_SECRET),
];

/// Each operation of `library.curate` Bindery never does.
const NOT_CURATED: &[Reasoned] = &[
    never(library::curate::lookup::OPERATION, BOOKS_ALONE),
    never(library::curate::add_plan::OPERATION, BOOKS_ALONE),
    never(library::curate::add::OPERATION, BOOKS_ALONE),
    never(library::curate::catalogued::OPERATION, BOOKS_ALONE),
    never(library::curate::held_title::OPERATION, BOOKS_ALONE),
    never(library::curate::request::OPERATION, BOOKS_ALONE),
    never(library::curate::remove::OPERATION, BOOKS_ALONE),
    never(library::curate::search_upgrades::OPERATION, BOOKS_ALONE),
    never(library::curate::cutoff_unmet::OPERATION, BOOKS_ALONE),
    never(library::curate::files::OPERATION, BOOKS_ALONE),
    never(library::curate::delete_files::OPERATION, BOOKS_ALONE),
    never(library::curate::hardlinks::OPERATION, NO_HARDLINKS),
    never(library::curate::set_hardlinks::OPERATION, NO_HARDLINKS),
    never(library::curate::records::OPERATION, NO_RECORDS),
    never(library::curate::carry::OPERATION, NO_RECORDS),
    never(library::curate::custom_formats::OPERATION, NO_FORMATS),
    never(library::curate::remove_custom_format::OPERATION, NO_FORMATS),
    never(library::curate::matched::OPERATION, NO_FORMATS),
    never(library::curate::apply_music_format::OPERATION, NO_MUSIC),
    never(library::curate::events::OPERATION, NOT_RECOUNTED),
];

/// Each contract this adapter speaks, and what it offers of it.
pub(crate) const SPEAKS: &[Spoken] = &[
    owner::claim::speaking(OWNER_MINOR).without(NOT_CLAIMED),
    indexer::pull::speaking(PULL_MINOR),
    library::curate::speaking(LIBRARY_MINOR).without(NOT_CURATED),
    books::curate::speaking(BOOKS_MINOR),
];

/// `operation`, refused whatever is asked, with `why`.
const fn never(operation: Named, why: &'static str) -> Reasoned {
    Reasoned { operation, why }
}
