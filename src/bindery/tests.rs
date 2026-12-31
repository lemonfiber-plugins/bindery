use std::sync::Arc;

use lemonfiber_adapter_kit::credential::Account;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{
    AggregatorAt, Failure, KnownAggregator, Protocol, PullsIndexers as _,
};

use super::Bindery;

pub(super) const KEY: &str = "abcdefghijklmnop";

pub(super) const USERNAME: &str = "qrstuvwx";

pub(super) const PASSWORD: &str = "ABCDEFGHIJKLMNOP";

/// A directory that holds no account.
struct Unheld;

impl lemonfiber_adapter_kit::credential::AccountHolding for Unheld {
    fn account(&self) -> Result<Account, String> {
        Err("upstream.json could not be read: not found".to_owned())
    }
}

struct Missing;

impl lemonfiber_adapter_kit::credential::Holding for Missing {
    fn key(&self) -> Result<String, String> {
        Err("upstream.json could not be read: not found".to_owned())
    }
}

pub(super) fn bindery(fake: &Arc<Fake>) -> Bindery {
    Bindery::new(
        fake.clone(),
        "http://bindery:8787",
        Arc::new(KEY.to_owned()),
        Arc::new(Account {
            username: USERNAME.to_owned(),
            password: PASSWORD.to_owned(),
        }),
    )
}

pub(super) fn asked(fake: &Fake) -> Vec<(Method, String, Option<serde_json::Value>)> {
    fake.requests()
        .into_iter()
        .map(|one| {
            (
                one.method,
                one.url.trim_start_matches("http://bindery:8787").to_owned(),
                one.body
                    .as_deref()
                    .and_then(|body| serde_json::from_str(body).ok()),
            )
        })
        .collect()
}

fn aggregator(protocol: &str) -> AggregatorAt {
    AggregatorAt {
        name: "conformance".to_owned(),
        url: "http://prowlarr:9696".to_owned(),
        protocol: Protocol(protocol.to_owned()),
        key: "the-aggregator-key".to_owned(),
    }
}

#[tokio::test]
async fn every_call_carries_the_key_and_a_body_says_it_is_json() {
    let fake = Fake::always(Answer::reply(201, "{}"));
    assert!(bindery(&fake)
        .add_aggregator(&aggregator("servarr"))
        .await
        .is_ok());
    assert!(fake.requests().iter().all(|one| {
        one.headers
            .iter()
            .any(|(name, value)| name == "X-Api-Key" && value == KEY)
            && one
                .headers
                .iter()
                .any(|(name, value)| name == "Content-Type" && value == "application/json")
    }));
}

#[tokio::test]
async fn the_prowlarr_instances_bindery_pulls_from_are_answered_by_id_address_and_whether_a_key_is_held(
) {
    let fake = Fake::always(Answer::reply(
        200,
        r#"[{"id":3,"url":"http://prowlarr:9696","apiKey":"","apiKeyConfigured":true},{"id":4}]"#,
    ));
    assert_eq!(
        bindery(&fake).aggregators().await.ok(),
        Some(vec![
            KnownAggregator {
                id: "3".to_owned(),
                url: "http://prowlarr:9696".to_owned(),
                keyed: true,
            },
            KnownAggregator {
                id: "4".to_owned(),
                url: String::new(),
                keyed: false,
            },
        ])
    );
    assert_eq!(
        asked(&fake),
        [(Method::Get, "/api/v1/prowlarr".to_owned(), None)]
    );
}

#[tokio::test]
async fn a_prowlarr_is_added_with_its_key_to_be_read_on_every_start() {
    let fake = Fake::always(Answer::reply(201, "{}"));
    assert!(bindery(&fake)
        .add_aggregator(&aggregator("servarr"))
        .await
        .is_ok());
    assert_eq!(
        asked(&fake),
        [(
            Method::Post,
            "/api/v1/prowlarr".to_owned(),
            Some(serde_json::json!({
                "name": "conformance",
                "url": "http://prowlarr:9696",
                "apiKey": "the-aggregator-key",
                "syncOnStartup": true,
                "enabled": true,
            }))
        )]
    );
    let refused = Fake::always(Answer::reply(400, r#"{"error":"url is required"}"#));
    assert!(matches!(
        bindery(&refused)
            .add_aggregator(&aggregator("servarr"))
            .await,
        Err(Failure::Refused { .. })
    ));
}

#[tokio::test]
async fn bindery_reads_its_indexers_again_from_every_prowlarr_it_reads_from() {
    let fake = Fake::by_route(vec![
        (
            Method::Get,
            "/prowlarr",
            Answer::reply(
                200,
                r#"[{"id":3,"enabled":true},{"id":4,"enabled":false},{"id":5,"enabled":true}]"#,
            ),
        ),
        (
            Method::Post,
            "/sync",
            Answer::reply(200, r#"{"added":2,"updated":0,"removed":0}"#),
        ),
    ]);
    assert!(bindery(&fake).pull().await.is_ok());
    assert_eq!(
        asked(&fake),
        [
            (Method::Get, "/api/v1/prowlarr".to_owned(), None),
            (Method::Post, "/api/v1/prowlarr/3/sync".to_owned(), None),
            (Method::Post, "/api/v1/prowlarr/5/sync".to_owned(), None),
        ]
    );
    let none = Fake::always(Answer::reply(200, "[]"));
    assert!(bindery(&none).pull().await.is_ok());
    assert_eq!(
        asked(&none),
        [(Method::Get, "/api/v1/prowlarr".to_owned(), None)]
    );
    let unreached = Fake::by_route(vec![
        (
            Method::Get,
            "/prowlarr",
            Answer::reply(200, r#"[{"id":3,"enabled":true}]"#),
        ),
        (
            Method::Post,
            "/sync",
            Answer::reply(
                502,
                r#"{"error":"fetch prowlarr indexers: connection refused"}"#,
            ),
        ),
    ]);
    assert!(matches!(
        bindery(&unreached).pull().await,
        Err(Failure::Refused { detail, .. }) if detail.contains("connection refused")
    ));
}

#[tokio::test]
async fn an_aggregator_in_any_other_api_than_prowlarr_s_is_unsupported_and_bindery_is_not_asked() {
    let fake = Fake::silent();
    assert!(matches!(
        bindery(&fake)
            .add_aggregator(&aggregator("nzbhydra2"))
            .await,
        Err(Failure::Unsupported { service, .. }) if service == "bindery"
    ));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn without_a_key_nothing_is_asked_and_the_refusal_names_no_part_of_one() {
    let fake = Fake::silent();
    let keyless = Bindery::new(
        fake.clone(),
        "http://bindery:8787",
        Arc::new(Missing),
        Arc::new(Account {
            username: USERNAME.to_owned(),
            password: PASSWORD.to_owned(),
        }),
    );
    assert!(matches!(
        keyless.aggregators().await,
        Err(Failure::Refused { detail, .. }) if !detail.contains(KEY)
    ));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn an_unreadable_or_refused_answer_is_a_failure() {
    let unread = Fake::always(Answer::reply(200, "nope"));
    assert!(matches!(
        bindery(&unread).aggregators().await,
        Err(Failure::Refused { .. })
    ));
    let refused = Fake::always(Answer::reply(401, ""));
    assert!(matches!(
        bindery(&refused).aggregators().await,
        Err(Failure::Unauthorised { .. })
    ));
    assert!(matches!(
        bindery(&Fake::silent()).aggregators().await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn it_answers_while_bindery_says_it_is_healthy() {
    assert!(
        bindery(&Fake::always(Answer::reply(200, "{}")))
            .answers()
            .await
    );
    assert!(
        !bindery(&Fake::always(Answer::reply(503, "")))
            .answers()
            .await
    );
    assert!(!bindery(&Fake::silent()).answers().await);
}

const FRESH: &str = r#"{"authenticated":false,"setupRequired":true,"mode":"enabled"}"#;

const SET_UP: &str = r#"{"authenticated":false,"setupRequired":false,"mode":"enabled"}"#;

const HELD_BY_ADMINISTRATOR: &str = r#"{"authenticated":true,"setupRequired":false,"username":"qrstuvwx","role":"admin","mode":"enabled"}"#;

const ANSWERING_TO_OURS: &str =
    r#"{"mode":"enabled","apiKey":"abcdefghijklmnop","username":"qrstuvwx"}"#;

fn signed_in() -> Answer {
    Answer::Headed {
        status: 200,
        headers: vec![(
            "Set-Cookie".to_owned(),
            "bindery_session=opened; Path=/; HttpOnly; SameSite=Lax".to_owned(),
        )],
        body: r#"{"ok":true,"username":"qrstuvwx"}"#.to_owned(),
    }
}

fn refused_saying(outcome: Result<impl std::fmt::Debug, Failure>, said: &str) -> bool {
    matches!(outcome, Err(Failure::Refused { detail, .. }) if detail.contains(said))
}

#[tokio::test]
async fn only_an_account_that_administers_it_is_ours() {
    use lemonfiber_ports::service::{Owner, Ownership as _};
    for role in ["user", "requester", ""] {
        let member = Fake::in_turn(vec![
            Answer::reply(200, SET_UP),
            signed_in(),
            Answer::reply(
                200,
                format!(r#"{{"authenticated":true,"username":"reader","role":"{role}"}}"#),
            ),
        ]);
        assert!(
            matches!(bindery(&member).owner().await, Ok(Owner::Theirs)),
            "{role}"
        );
    }
}

#[tokio::test]
async fn an_account_bindery_does_not_describe_is_refused_and_never_ours() {
    use lemonfiber_ports::service::Ownership as _;
    let anybody =
        r#"{"authenticated":true,"setupRequired":false,"role":"admin","mode":"disabled"}"#;
    for (login, status, said) in [
        (signed_in(), Answer::reply(200, anybody), "whose session"),
        (
            signed_in(),
            Answer::reply(200, "nope"),
            "signed in could not be read",
        ),
        (
            Answer::reply(200, r#"{"ok":true}"#),
            Answer::reply(200, HELD_BY_ADMINISTRATOR),
            "opened no session",
        ),
    ] {
        let fake = Fake::in_turn(vec![Answer::reply(200, SET_UP), login, status]);
        assert!(refused_saying(bindery(&fake).owner().await, said), "{said}");
    }
}

#[tokio::test]
async fn a_bindery_answering_to_another_key_is_refused_asking_for_it_and_never_ours() {
    use lemonfiber_ports::service::Ownership as _;
    for (config, expected) in [
        (
            Answer::reply(200, r#"{"mode":"enabled","apiKey":"another-key"}"#),
            "answers its API to another key",
        ),
        (
            Answer::reply(200, "nope"),
            "answers its API to could not be read",
        ),
        (Answer::reply(500, "another-key"), "HTTP 500"),
    ] {
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SET_UP),
            signed_in(),
            Answer::reply(200, HELD_BY_ADMINISTRATOR),
            config,
        ]);
        let said = format!("{:?}", bindery(&fake).owner().await);
        assert!(said.contains(expected), "{said}");
        assert!(!said.contains("another-key") && !said.contains(KEY));
    }
}

#[tokio::test]
async fn no_refusal_repeats_the_account_bindery_said_back() {
    use lemonfiber_ports::service::Ownership as _;
    let echo = format!("no such account {USERNAME} with {PASSWORD}");
    let signing = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(400, &echo)]);
    let claiming = Fake::in_turn(vec![Answer::reply(200, FRESH), Answer::reply(400, &echo)]);
    for said in [
        format!("{:?}", bindery(&signing).owner().await),
        format!("{:?}", bindery(&claiming).claim().await),
    ] {
        assert!(said.contains("HTTP 400"), "{said}");
        assert!(!said.contains(USERNAME) && !said.contains(PASSWORD));
    }
}

fn administrator() -> serde_json::Value {
    serde_json::json!({ "username": USERNAME, "password": PASSWORD })
}

#[tokio::test]
async fn a_bindery_nobody_has_set_up_is_open_and_one_set_up_is_ours_only_where_this_administrator_signs_in(
) {
    use lemonfiber_ports::service::{Owner, Ownership as _};
    let fresh = Fake::in_turn(vec![Answer::reply(200, FRESH)]);
    assert!(matches!(bindery(&fresh).owner().await, Ok(Owner::Open)));
    assert_eq!(
        asked(&fresh),
        [(Method::Get, "/api/v1/auth/status".to_owned(), None)]
    );
    let ours = Fake::in_turn(vec![
        Answer::reply(200, SET_UP),
        signed_in(),
        Answer::reply(200, HELD_BY_ADMINISTRATOR),
        Answer::reply(200, ANSWERING_TO_OURS),
    ]);
    assert!(matches!(bindery(&ours).owner().await, Ok(Owner::Ours)));
    assert_eq!(
        asked(&ours).get(1),
        Some(&(
            Method::Post,
            "/api/v1/auth/login".to_owned(),
            Some(administrator())
        ))
    );
    let on_session: Vec<_> = ours
        .requests()
        .into_iter()
        .skip(2)
        .map(|one| (one.url, one.headers))
        .collect();
    assert_eq!(
        on_session,
        ["status", "config"].map(|path| (
            format!("http://bindery:8787/api/v1/auth/{path}"),
            vec![("Cookie".to_owned(), "bindery_session=opened".to_owned())]
        ))
    );
    let theirs = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(401, "")]);
    assert!(matches!(bindery(&theirs).owner().await, Ok(Owner::Theirs)));
    let passwordless = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(403, "")]);
    assert!(refused_saying(
        bindery(&passwordless).owner().await,
        "takes no sign-in with a password"
    ));
    let limited = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(429, "")]);
    assert!(matches!(
        bindery(&limited).owner().await,
        Err(Failure::Unavailable { .. })
    ));
    let unread = Fake::in_turn(vec![Answer::reply(200, "nope")]);
    assert!(matches!(
        bindery(&unread).owner().await,
        Err(Failure::Refused { .. })
    ));
}

#[tokio::test]
async fn a_bindery_nobody_has_set_up_is_claimed_for_this_administrator_and_one_set_up_is_left_as_it_is(
) {
    use lemonfiber_ports::service::{Claim, Owner, Ownership as _};
    let fresh = Fake::in_turn(vec![
        Answer::reply(200, FRESH),
        Answer::reply(200, r#"{"ok":true}"#),
    ]);
    assert!(matches!(
        bindery(&fresh).claim().await,
        Ok(Claim::Held(Owner::Ours))
    ));
    assert_eq!(
        asked(&fresh),
        [
            (Method::Get, "/api/v1/auth/status".to_owned(), None),
            (
                Method::Post,
                "/api/v1/auth/setup".to_owned(),
                Some(administrator())
            ),
        ]
    );
    let theirs = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(401, "")]);
    assert!(matches!(
        bindery(&theirs).claim().await,
        Ok(Claim::Held(Owner::Theirs))
    ));
    assert!(asked(&theirs)
        .iter()
        .all(|(_, path, _)| path != "/api/v1/auth/setup"));
    let raced = Fake::in_turn(vec![
        Answer::reply(200, FRESH),
        Answer::reply(409, r#"{"error":"setup already complete"}"#),
        Answer::reply(200, SET_UP),
        Answer::reply(401, ""),
    ]);
    assert!(matches!(
        bindery(&raced).claim().await,
        Ok(Claim::Held(Owner::Theirs))
    ));
    let refused = Fake::in_turn(vec![Answer::reply(200, FRESH), Answer::reply(400, "")]);
    assert!(matches!(
        bindery(&refused).claim().await,
        Err(Failure::Refused { .. })
    ));
}

fn sign_ins(fake: &Fake) -> usize {
    asked(fake)
        .iter()
        .filter(|(_, path, _)| path == "/api/v1/auth/login")
        .count()
}

/// How long Bindery counts a wrong sign-in, and shuts out whoever made too many.
const COUNTED: std::time::Duration = std::time::Duration::from_secs(900);

#[tokio::test(start_paused = true)]
async fn an_account_bindery_refused_is_theirs_from_memory_until_bindery_forgets_the_refusal() {
    use lemonfiber_ports::service::{Owner, Ownership as _};
    let fake = Fake::by_path(vec![
        ("/auth/status", Answer::reply(200, SET_UP)),
        ("/auth/login", Answer::reply(401, "")),
    ]);
    let bindery = bindery(&fake);
    for _ in 0..6 {
        assert!(matches!(bindery.owner().await, Ok(Owner::Theirs)));
    }
    assert_eq!(sign_ins(&fake), 1);
    tokio::time::advance(COUNTED).await;
    assert!(matches!(bindery.owner().await, Ok(Owner::Theirs)));
    assert_eq!(sign_ins(&fake), 2);
}

#[tokio::test]
async fn an_account_is_signed_in_with_once_more_after_bindery_did_not_answer() {
    use lemonfiber_ports::service::Ownership as _;
    let fake = Fake::by_path_in_turn(vec![
        ("/auth/status", vec![Answer::reply(200, SET_UP)]),
        ("/auth/login", vec![Answer::reply(401, "")]),
        (
            "/health",
            vec![Answer::reply(503, ""), Answer::unreached("refused")],
        ),
    ]);
    let bindery = bindery(&fake);
    let mut after = Vec::new();
    for _ in 0..2 {
        assert!(bindery.owner().await.is_ok());
        assert!(!bindery.answers().await);
        assert!(bindery.owner().await.is_ok());
        after.push(sign_ins(&fake));
    }
    assert_eq!(after, [1, 2]);
    for _ in 0..6 {
        assert!(!bindery.answers().await);
        assert!(bindery.owner().await.is_ok());
    }
    assert_eq!(sign_ins(&fake), 3);
}

#[tokio::test(start_paused = true)]
async fn a_bindery_that_shuts_out_is_left_alone_and_its_account_is_not_called_refused() {
    use lemonfiber_ports::service::Ownership as _;
    let fake = Fake::by_path(vec![
        ("/auth/status", Answer::reply(200, SET_UP)),
        ("/auth/login", Answer::reply(429, "")),
    ]);
    let bindery = bindery(&fake);
    for _ in 0..3 {
        assert!(matches!(
            bindery.owner().await,
            Err(Failure::Unavailable { .. })
        ));
    }
    assert_eq!(sign_ins(&fake), 1);
    tokio::time::advance(COUNTED).await;
    assert!(bindery.owner().await.is_err());
    assert_eq!(sign_ins(&fake), 2);
}

#[tokio::test(start_paused = true)]
async fn an_account_bindery_was_set_up_with_is_signed_in_with_after_an_earlier_refusal() {
    use lemonfiber_ports::service::{Claim, Owner, Ownership as _};
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SET_UP),
        Answer::reply(401, ""),
        Answer::reply(200, FRESH),
        Answer::reply(200, r#"{"ok":true}"#),
        Answer::reply(200, SET_UP),
        signed_in(),
        Answer::reply(200, HELD_BY_ADMINISTRATOR),
        Answer::reply(200, ANSWERING_TO_OURS),
    ]);
    let bindery = bindery(&fake);
    assert!(matches!(bindery.owner().await, Ok(Owner::Theirs)));
    assert!(matches!(
        bindery.claim().await,
        Ok(Claim::Held(Owner::Ours))
    ));
    assert!(matches!(bindery.owner().await, Ok(Owner::Ours)));
    assert_eq!(sign_ins(&fake), 2);
}

#[tokio::test]
async fn without_the_administrator_nothing_is_set_up_and_the_refusal_names_no_part_of_one() {
    use lemonfiber_ports::service::Ownership as _;
    let fake = Fake::in_turn(vec![Answer::reply(200, FRESH)]);
    let nameless = Bindery::new(
        fake.clone(),
        "http://bindery:8787",
        Arc::new(KEY.to_owned()),
        Arc::new(Unheld),
    );
    assert!(matches!(
        nameless.claim().await,
        Err(Failure::Refused { detail, .. }) if !detail.contains(USERNAME) && !detail.contains(KEY)
    ));
    assert_eq!(fake.requests().len(), 1);
}

#[tokio::test]
async fn the_account_bindery_is_claimed_through_is_named_by_no_outside_service() {
    use lemonfiber_ports::service::Ownership as _;
    let fake = Fake::silent();
    assert!(matches!(
        bindery(&fake).claimed_by().await,
        Err(Failure::Unsupported { service, .. }) if service == "bindery"
    ));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn the_account_bindery_is_claimed_through_is_opted_out_of_no_outside_service() {
    use lemonfiber_ports::service::Ownership as _;
    let fake = Fake::silent();
    assert!(matches!(
        bindery(&fake).opt_out().await,
        Err(Failure::Unsupported { service, .. }) if service == "bindery"
    ));
    assert!(fake.requests().is_empty());
}

/// Each account as the core hands it over: written into a directory's `upstream.json` and
/// read back from there. A name with a space and quotes, and an email address, each with a
/// password holding a space, quotes and letters outside ASCII.
fn handed_over() -> Vec<(Account, lemonfiber_adapter_kit::credential::UpstreamAccount)> {
    use lemonfiber_contract::adapter::{UPSTREAM_FILE, UPSTREAM_PASSWORD, UPSTREAM_USERNAME};
    [r#"Jane "J" Doe"#, "jane.doe@example.org"]
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let account = Account {
                username: (*name).to_owned(),
                password: r#"pä "ss":w/ørd '&=+!"#.to_owned(),
            };
            let directory =
                std::env::temp_dir().join(format!("bindery-adapter-{}-{at}", std::process::id()));
            assert!(std::fs::create_dir_all(&directory).is_ok());
            let written = serde_json::json!({
                UPSTREAM_USERNAME: account.username,
                UPSTREAM_PASSWORD: account.password,
            });
            assert!(std::fs::write(directory.join(UPSTREAM_FILE), written.to_string()).is_ok());
            let held =
                lemonfiber_adapter_kit::credential::UpstreamAccount::in_directory(&directory);
            (account, held)
        })
        .collect()
}

#[tokio::test]
async fn an_account_is_presented_as_it_is_spelled() {
    use lemonfiber_ports::service::Ownership as _;
    for (account, held) in handed_over() {
        let fake = Fake::in_turn(vec![Answer::reply(200, SET_UP), Answer::reply(401, "")]);
        let theirs = Bindery::new(
            fake.clone(),
            "http://bindery:8787",
            Arc::new(KEY.to_owned()),
            Arc::new(held),
        );
        assert!(theirs.owner().await.is_ok());
        assert_eq!(
            asked(&fake).pop().and_then(|(_, _, body)| body),
            Some(serde_json::json!({
                "username": account.username,
                "password": account.password,
            }))
        );
    }
}
