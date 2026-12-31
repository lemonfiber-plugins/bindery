use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{BookCurating as _, BookUnit};

use super::super::super::tests::{asked, bindery};
use super::{dune, herbert, ok, refused, saga, DUNE, HERBERT, SERIES};

const LIBRARIES: &str = r#"{"directories":["/data/media/books","/data/media/audiobooks"]}"#;

const EPUB: &str = "/data/media/books/Frank Herbert/Dune/Dune.epub";

const FOLDER: &str = "/data/media/audiobooks/Frank Herbert/Dune";

/// The library's one book, by the author Bindery follows by themselves, with a file where
/// `held` says so.
fn shelved(held: &str) -> Answer {
    ok(&format!(
        r#"{{"items":[{{"id":4,"foreignBookId":"{DUNE}","title":"Dune","authorId":2{held}}}]}}"#
    ))
}

fn followed(monitored: bool, books: &str) -> Answer {
    ok(&format!(
        r#"{{"id":2,"foreignAuthorId":"{HERBERT}","authorName":"Frank Herbert","monitored":{monitored},"books":[{books}]}}"#
    ))
}

fn tracked(paths: &[&str]) -> Answer {
    let files: Vec<String> = paths
        .iter()
        .map(|path| format!(r#"{{"path":"{path}","format":"ebook"}}"#))
        .collect();
    ok(&format!(
        r#"{{"id":4,"title":"Dune","bookFiles":[{}]}}"#,
        files.join(",")
    ))
}

fn listing(names: &[&str]) -> Answer {
    let files: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"name":"{name}","sizeBytes":1}}"#))
        .collect();
    ok(&format!(
        r#"{{"files":[{}],"truncated":false}}"#,
        files.join(",")
    ))
}

fn scan(units: &[(&str, &str)]) -> Answer {
    let items: Vec<String> = units
        .iter()
        .map(|(path, format)| format!(r#"{{"path":"{path}","detectedFormat":"{format}"}}"#))
        .collect();
    ok(&format!(
        r#"{{"items":[{}],"truncated":false}}"#,
        items.join(",")
    ))
}

const STAYS: &str = "it leaves a folder of the book standing with every file in it, since the \
     folder may hold another book";

const HELD: &str = r#","status":"imported","ebookFilePath":"somewhere""#;

/// A Bindery holding one book whose author stays, tracked at `paths`, with `listing` behind
/// each and `scan` what stands in its folder.
fn holding(paths: &[&str], listing: Answer, scan: Answer) -> Arc<Fake> {
    Fake::by_route(vec![
        (Method::Get, "/book?search", shelved(HELD)),
        (Method::Get, "/author/2", followed(true, "")),
        (Method::Get, "/book/4/files?", listing),
        (Method::Get, "/book/4", tracked(paths)),
        (Method::Get, "/manual-import/folders", ok(LIBRARIES)),
        (Method::Get, "/manual-import/scan?", scan),
    ])
}

fn only_read(fake: &Fake) -> bool {
    asked(fake)
        .iter()
        .all(|(method, _, _)| *method == Method::Get)
}

#[tokio::test]
async fn a_book_of_one_file_is_that_file() {
    let fake = holding(&[EPUB], listing(&["Dune.epub"]), scan(&[(EPUB, "ebook")]));

    let files = bindery(&fake).files(BookUnit::Book, &dune()).await;

    assert_eq!(files.ok(), Some(vec![EPUB.to_owned()]));
    assert!(only_read(&fake));
    assert!(fake.asked_for(
        "/queue/manual-import/scan?path=%2Fdata%2Fmedia%2Fbooks%2FFrank+Herbert%2FDune&includeImported=true"
    ));
}

#[tokio::test]
async fn a_file_with_another_of_its_name_beside_it_is_known_only_where_both_are_the_book_s() {
    let mobi = "/data/media/books/Frank Herbert/Dune/dune.mobi";
    let beside = || {
        scan(&[
            (EPUB, "ebook"),
            (mobi, "ebook"),
            ("/data/media/books/Frank Herbert/Dune/Messiah.epub", "ebook"),
            (
                "/data/media/books/Frank Herbert/Dune/More/Dune.epub",
                "ebook",
            ),
        ])
    };

    let alone = holding(&[EPUB], listing(&["Dune.epub"]), beside());
    assert_eq!(
        refused(bindery(&alone).files(BookUnit::Book, &dune()).await.err()),
        "a file beside the book's has its name, and it does not say which book that is of"
    );

    let both = Fake::by_route(vec![
        (Method::Get, "/book?search", shelved(HELD)),
        (Method::Get, "/author/2", followed(true, "")),
        (Method::Get, "Dune.epub", listing(&["Dune.epub"])),
        (Method::Get, "dune.mobi", listing(&["dune.mobi"])),
        (Method::Get, "/book/4", tracked(&[EPUB, mobi])),
        (Method::Get, "/manual-import/folders", ok(LIBRARIES)),
        (Method::Get, "/manual-import/scan?", beside()),
    ]);
    assert_eq!(
        bindery(&both).files(BookUnit::Book, &dune()).await.ok(),
        Some(vec![EPUB.to_owned(), mobi.to_owned()])
    );
    assert_eq!(
        asked(&both)
            .iter()
            .filter(|(_, path, _)| path.contains("/scan?"))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_folder_that_is_one_book_s_goes_whole() {
    for (units, listed) in [
        (vec!["Dune.m4b"], vec!["Dune.m4b"]),
        (
            vec!["Dune.m4b", "dune.epub"],
            vec![
                "Dune.m4b",
                "dune.epub",
                "Cover.jpg",
                "Dune.cue",
                "metadata.opf",
                "._Dune.m4b",
                ".DS_Store",
            ],
        ),
    ] {
        let fake = holding(&[FOLDER], listing(&listed), found(&units));

        assert_eq!(
            bindery(&fake).files(BookUnit::Book, &dune()).await.ok(),
            Some(vec![FOLDER.to_owned()]),
            "{listed:?}"
        );
    }
}

/// `names` in the audiobook's folder, each in the format its ending says.
fn found(names: &[&str]) -> Answer {
    let paths: Vec<(String, &str)> = names
        .iter()
        .map(|name| {
            let ending = name.rsplit_once('.').map(|(_, ending)| ending);
            let format = if ending == Some("epub") {
                "ebook"
            } else {
                "audiobook"
            };
            (format!("{FOLDER}/{name}"), format)
        })
        .collect();
    let units: Vec<(&str, &str)> = paths
        .iter()
        .map(|(path, format)| (path.as_str(), *format))
        .collect();
    scan(&units)
}

#[tokio::test]
async fn a_folder_that_may_hold_another_book_stays_and_the_files_are_not_answered_in_part() {
    for (units, listed) in [
        (vec!["1.m4b", "2.m4b"], vec!["1.m4b", "2.m4b"]),
        (vec!["a.epub", "b.epub"], vec!["a.epub", "b.epub"]),
        (vec![], vec!["Dune.cue"]),
        (
            vec!["Dune.m4b", "Messiah.epub"],
            vec!["Dune.m4b", "Messiah.epub"],
        ),
        (vec!["Dune.m4b"], vec!["Dune.m4b", "notes.docx"]),
        (vec!["Dune.m4b"], vec!["Dune.m4b", "Messiah.jpg"]),
        (vec!["Dune.m4b"], vec!["Dune.m4b", "scans/cover.jpg"]),
        (vec!["Dune.m4b"], vec!["Dune.m4b", "README"]),
    ] {
        let fake = holding(&[FOLDER], listing(&listed), found(&units));

        assert_eq!(
            refused(bindery(&fake).files(BookUnit::Book, &dune()).await.err()),
            STAYS,
            "{listed:?}"
        );
    }
}

#[tokio::test]
async fn a_library_stays_and_so_does_a_folder_right_below_one_that_holds_a_cover() {
    let library = "/data/media/audiobooks";
    let fake = holding(&[library], listing(&["Dune.m4b"]), scan(&[]));
    assert_eq!(
        refused(bindery(&fake).files(BookUnit::Book, &dune()).await.err()),
        STAYS
    );

    let below = "/data/media/audiobooks/Dune";
    let inside = || scan(&[("/data/media/audiobooks/Dune/Dune.m4b", "audiobook")]);
    for (listed, goes) in [
        (vec!["Dune.m4b", "cover.jpg"], false),
        (vec!["Dune.m4b", "Dune.jpg"], true),
    ] {
        let fake = holding(&[below], listing(&listed), inside());
        assert_eq!(
            bindery(&fake).files(BookUnit::Book, &dune()).await.is_ok(),
            goes,
            "{listed:?}"
        );
    }
}

#[tokio::test]
async fn what_bindery_s_answers_leave_open_is_not_known() {
    let truncated = r#"{"files":[],"items":[],"truncated":true}"#;
    for (paths, listed, scanned, said) in [
        (
            vec![],
            listing(&[]),
            scan(&[]),
            "it holds a book here and does not say where its files are",
        ),
        (
            vec![EPUB],
            ok(truncated),
            scan(&[]),
            "a folder of the book holds more files than it lists",
        ),
        (
            vec![EPUB],
            listing(&["Dune.epub"]),
            ok(truncated),
            "a folder of the book holds more files than it lists",
        ),
        (
            vec![EPUB],
            listing(&["Dune.epub"]),
            scan(&[]),
            "a file of the book is not where it says it is",
        ),
        (
            vec![FOLDER],
            listing(&["notes.txt"]),
            found(&["Dune.m4b"]),
            "a folder of the book holds a file it does not list among the book's",
        ),
        (
            vec![FOLDER],
            listing(&["CD1/Dune.m4b"]),
            found(&["CD1/Dune.m4b"]),
            "a folder of the book holds a file it does not list among the book's",
        ),
    ] {
        let fake = holding(&paths, listed, scanned);

        assert_eq!(
            refused(bindery(&fake).files(BookUnit::Book, &dune()).await.err()),
            said
        );
        assert!(only_read(&fake));
    }
}

#[tokio::test]
async fn a_book_taking_its_author_along_takes_the_files_of_every_book_of_theirs() {
    let other = "/data/media/books/Frank Herbert/Whipping Star/Whipping Star.epub";
    let fake = Fake::by_route(vec![
        (Method::Get, "/book?search", shelved("")),
        (
            Method::Get,
            "/author/2",
            followed(
                false,
                r#"{"id":4,"monitored":true},{"id":9,"status":"skipped"}"#,
            ),
        ),
        (
            Method::Get,
            "/book?authorId=2&includeExcluded=true",
            ok(
                r#"{"items":[{"id":4,"monitored":true},{"id":8,"excluded":true,"status":"skipped","ebookFilePath":"somewhere"},{"id":9,"status":"skipped"}]}"#,
            ),
        ),
        (
            Method::Get,
            "/book/8/files?",
            listing(&["Whipping Star.epub"]),
        ),
        (Method::Get, "/book/8", tracked(&[other])),
        (Method::Get, "/manual-import/folders", ok(LIBRARIES)),
        (
            Method::Get,
            "/manual-import/scan?",
            scan(&[(other, "ebook")]),
        ),
    ]);

    let files = bindery(&fake).files(BookUnit::Book, &dune()).await;

    assert_eq!(files.ok(), Some(vec![other.to_owned()]));
    assert!(only_read(&fake));
}

#[tokio::test]
async fn an_author_is_every_book_of_theirs_read_a_page_at_a_time() {
    let page: Vec<String> = (1..=500).map(|id| format!(r#"{{"id":{id}}}"#)).collect();
    let fake = Fake::by_route(vec![
        (
            Method::Get,
            "/author?",
            ok(&format!(
                r#"{{"items":[{{"id":2,"foreignAuthorId":"{HERBERT}","authorName":"Frank Herbert"}}]}}"#
            )),
        ),
        (
            Method::Get,
            "offset=500",
            ok(r#"{"items":[{"id":501,"status":"imported"}]}"#),
        ),
        (
            Method::Get,
            "/book?authorId=2",
            ok(&format!(r#"{{"items":[{}]}}"#, page.join(","))),
        ),
        (Method::Get, "/book/501/files?", listing(&["Dune.epub"])),
        (Method::Get, "/book/501", tracked(&[EPUB])),
        (Method::Get, "/manual-import/folders", ok(LIBRARIES)),
        (
            Method::Get,
            "/manual-import/scan?",
            scan(&[(EPUB, "ebook")]),
        ),
    ]);

    let files = bindery(&fake).files(BookUnit::Author, &herbert()).await;

    assert_eq!(files.ok(), Some(vec![EPUB.to_owned()]));
}

#[tokio::test]
async fn a_series_is_every_book_of_it_and_nothing_of_an_author_who_stays() {
    let fake = Fake::by_route(vec![
        (
            Method::Get,
            "/series",
            ok(&format!(
                r#"[{{"id":7,"foreignSeriesId":"{SERIES}","books":[
                    {{"book":{{"id":4,"authorId":2,"status":"imported"}}}},
                    {{"book":{{"id":5,"authorId":0}}}},{{}}]}}]"#
            )),
        ),
        (Method::Get, "/author/2", followed(true, "")),
        (Method::Get, "/book/4/files?", listing(&["Dune.epub"])),
        (Method::Get, "/book/4", tracked(&[EPUB])),
        (Method::Get, "/manual-import/folders", ok(LIBRARIES)),
        (
            Method::Get,
            "/manual-import/scan?",
            scan(&[(EPUB, "ebook")]),
        ),
    ]);

    let files = bindery(&fake).files(BookUnit::Series, &saga()).await;

    assert_eq!(files.ok(), Some(vec![EPUB.to_owned()]));
    assert!(!fake.asked_for("/book?authorId"));
}

#[tokio::test]
async fn what_bindery_does_not_hold_has_no_file() {
    let fake = Fake::by_route(vec![
        (Method::Get, "/book?", ok(r#"{"items":[]}"#)),
        (Method::Get, "/author?", ok(r#"{"items":[]}"#)),
        (Method::Get, "/series", ok("[]")),
    ]);
    let curator = bindery(&fake);
    for (unit, reference) in [
        (BookUnit::Book, dune()),
        (BookUnit::Author, herbert()),
        (BookUnit::Series, saga()),
        (BookUnit::Book, "conformance".to_owned()),
    ] {
        assert_eq!(
            curator.files(unit, &reference).await.ok(),
            Some(Vec::new()),
            "{unit:?} {reference}"
        );
    }
    assert_eq!(asked(&fake).len(), 3);
}
