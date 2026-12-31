//! What Bindery deletes from the disk with a book, of each path it tracks for it. A file goes
//! with every book file beside it of the same name but for its ending. A folder goes whole
//! where everything in it is one book's, and otherwise stays with all that is in it. A book
//! any file of which stays, or of which Bindery's answers leave that open, is refused rather
//! than answered in part, so nobody takes what stays for gone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_ports::service::Failure;

use super::wire::{Listed, Listing, Roots, Scan, Unit};
use super::{Bindery, BOOKS};

/// Where Bindery lists its library folders.
const LIBRARIES: &str = "/queue/manual-import/folders";

/// Where Bindery lists the book files in a folder.
const SCANNED: &str = "/queue/manual-import/scan";

const THE_LIBRARIES: &str = "Bindery's library folders could not be read";

const THE_FOLDER: &str = "the folder of the book could not be read";

const THE_FILES: &str = "the files of the book could not be read";

const AUDIOBOOK: &str = "audiobook";

/// Said where Bindery leaves a folder of the book standing.
const STAYS: &str = "it leaves a folder of the book standing with every file in it, since the \
     folder may hold another book";

/// Said where a folder holds more than Bindery lists at once.
const TOO_MANY: &str = "a folder of the book holds more files than it lists";

/// Said where a file of the book is not found where it is tracked.
const NOT_THERE: &str = "a file of the book is not where it says it is";

/// Said where another file of the same name stands beside the book's.
const BESIDE: &str =
    "a file beside the book's has its name, and it does not say which book that is of";

/// Said where a folder of the book holds a file it does not list among the book's.
const UNLISTED: &str = "a folder of the book holds a file it does not list among the book's";

/// The files an operating system leaves in a folder, which Bindery counts as nobody's.
const LITTER: [&str; 3] = [".ds_store", "thumbs.db", "desktop.ini"];

/// How the file macOS leaves beside another on a share is named.
const LITTER_BESIDE: &str = "._";

/// The names Bindery takes for the cover or the metadata of the one book of a folder.
const OF_THE_FOLDER: [&str; 7] = [
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "metadata.opf",
];

/// The endings Bindery takes for a book's cover or metadata on a file of its name.
const OF_THE_BOOK: [&str; 8] = ["jpg", "jpeg", "png", "webp", "gif", "nfo", "cue", "opf"];

/// Of the paths `tracked`, each with the book it is tracked for, those Bindery deletes from
/// the disk where it deletes every one of those books.
pub(super) async fn going(
    bindery: &Bindery,
    tracked: &[(i64, String)],
) -> Result<Vec<String>, Failure> {
    if tracked.is_empty() {
        return Ok(Vec::new());
    }
    let roots: Roots = bindery.read(LIBRARIES, THE_LIBRARIES).await?;
    let mut looking = Looking {
        bindery,
        roots: roots.directories,
        own: tracked.iter().map(|(_, path)| path.as_str()).collect(),
        scanned: BTreeMap::new(),
    };
    let mut going = Vec::new();
    for (book, path) in tracked {
        let query = form_encoded(&[("path", path.as_str())]);
        let listing: Listing = bindery
            .read(&format!("{BOOKS}/{book}/files?{query}"), THE_FILES)
            .await?;
        if listing.truncated {
            return Err(bindery.endpoint.refused_itself(TOO_MANY));
        }
        let goes = if one_file(path, &listing.files) {
            looking.file(path).await?
        } else {
            looking.folder(path, &listing.files).await?
        };
        if !goes {
            return Err(bindery.endpoint.refused_itself(STAYS));
        }
        going.push(path.clone());
    }
    Ok(going)
}

/// Whether `listed`, what stands behind `path`, is the file `path` itself.
fn one_file(path: &str, listed: &[Listed]) -> bool {
    matches!(listed, [one] if Some(one.name.as_str()) == name(path))
}

struct Looking<'a> {
    bindery: &'a Bindery,
    roots: Vec<String>,
    own: BTreeSet<&'a str>,
    scanned: BTreeMap<String, Vec<Unit>>,
}

impl Looking<'_> {
    /// Whether the file at `path` goes, with nothing beside it that goes unsaid.
    async fn file(&mut self, path: &str) -> Result<bool, Failure> {
        let folder = parent(path).ok_or_else(|| self.not_known(NOT_THERE))?;
        let beside: Vec<Unit> = self
            .scan(folder)
            .await?
            .into_iter()
            .filter(|unit| parent(&unit.path) == Some(folder) && same_name(&unit.path, path))
            .collect();
        if !beside.iter().any(|unit| unit.path == path) {
            return Err(self.not_known(NOT_THERE));
        }
        if beside
            .iter()
            .all(|unit| self.own.contains(unit.path.as_str()))
        {
            Ok(true)
        } else {
            Err(self.not_known(BESIDE))
        }
    }

    /// Whether the folder at `path`, holding the files `listed` of the book, goes whole.
    async fn folder(&mut self, path: &str, listed: &[Listed]) -> Result<bool, Failure> {
        if self
            .roots
            .iter()
            .any(|root| Path::new(root).starts_with(path))
        {
            return Ok(false);
        }
        let units = self.scan(path).await?;
        let (audio, books): (Vec<&Unit>, Vec<&Unit>) = units
            .iter()
            .partition(|unit| unit.detected_format == AUDIOBOOK);
        if audio.len() > 1 || books.len() > 1 || units.is_empty() {
            return Ok(false);
        }
        let of_the_book: Vec<&str> = units
            .iter()
            .filter(|unit| parent(&unit.path) == Some(path))
            .filter_map(|unit| name(&unit.path))
            .collect();
        let is_listed = |one: &&str| listed.iter().any(|other| other.name == **one);
        if of_the_book.len() < units.len() || !of_the_book.iter().all(is_listed) {
            return Err(self.not_known(UNLISTED));
        }
        if let [first, second] = of_the_book.as_slice() {
            if !same_name(first, second) {
                return Ok(false);
            }
        }
        let below_a_library = self
            .roots
            .iter()
            .any(|root| parent(path) == Some(root.trim_end_matches('/')));
        Ok(listed
            .iter()
            .map(|one| one.name.as_str())
            .filter(|one| !of_the_book.contains(one) && !litter(one))
            .all(|one| beside_its_book(one, &of_the_book, !below_a_library)))
    }

    /// The book files in `folder`, whoever tracks them.
    async fn scan(&mut self, folder: &str) -> Result<Vec<Unit>, Failure> {
        if let Some(units) = self.scanned.get(folder) {
            return Ok(units.clone());
        }
        let query = form_encoded(&[("path", folder), ("includeImported", "true")]);
        let scan: Scan = self
            .bindery
            .read(&format!("{SCANNED}?{query}"), THE_FOLDER)
            .await?;
        if scan.truncated {
            return Err(self.not_known(TOO_MANY));
        }
        self.scanned.insert(folder.to_owned(), scan.items.clone());
        Ok(scan.items)
    }

    fn not_known(&self, why: &'static str) -> Failure {
        self.bindery.endpoint.refused_itself(why)
    }
}

/// Whether Bindery takes `file` for the cover or the metadata of the book whose files are
/// `of_the_book`, a name it reads for the whole folder counting where it is `alone` in it.
fn beside_its_book(file: &str, of_the_book: &[&str], alone: bool) -> bool {
    let lower = file.to_lowercase();
    if file.contains('/') {
        return false;
    }
    if OF_THE_FOLDER.contains(&lower.as_str()) {
        return alone;
    }
    Path::new(&lower)
        .extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| OF_THE_BOOK.contains(&ending))
        && of_the_book.iter().any(|book| same_name(book, file))
}

/// Whether the file `path` names is one an operating system leaves behind.
fn litter(path: &str) -> bool {
    name(path).is_some_and(|name| {
        name.starts_with(LITTER_BESIDE) || LITTER.contains(&name.to_lowercase().as_str())
    })
}

/// Whether `one` and `other` are named alike but for their endings, whatever their case.
fn same_name(one: &str, other: &str) -> bool {
    let stem = |path: &str| {
        Path::new(path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
    };
    stem(one) == stem(other)
}

fn name(path: &str) -> Option<&str> {
    Path::new(path).file_name().and_then(|name| name.to_str())
}

fn parent(path: &str) -> Option<&str> {
    Path::new(path).parent().and_then(|parent| parent.to_str())
}
