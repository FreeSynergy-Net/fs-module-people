//! The names words on the rig of the kit: the narrow reading (name and agent mark only), the page bound and the cursor.

mod common;

use common::{T0, rig};
use fs_core_objects_kit::me;
use fs_module_people::{Agent, NamesFault, me_create, names_find, names_get};

#[test]
fn the_agent_mark_follows_the_kind_and_unknown_is_never_a_human() {
    assert_eq!(Agent::of_kind("ai"), Agent::Yes);
    assert_eq!(Agent::of_kind("bot"), Agent::Yes);
    assert_eq!(Agent::of_kind("machine"), Agent::Yes);
    assert_eq!(Agent::of_kind("person"), Agent::No);
    assert_eq!(Agent::of_kind(""), Agent::Unknown);
    assert_eq!(Agent::of_kind("wizard"), Agent::Unknown);
    assert_eq!(Agent::Unknown.word(), "unknown");
}

#[tokio::test]
async fn names_get_answers_name_and_mark_only_and_not_a_foreign_record() {
    let rig = rig().await;
    let ada = me(1);
    let own = me_create(&rig.host, &rig.key, "Ada", &ada.write().unwrap(), T0 + 1)
        .await
        .unwrap()
        .person;
    let row = names_get(&rig.host, &ada, own).await.unwrap();
    assert_eq!((row.person, row.name.as_str()), (own, "Ada"));
    assert_eq!(row.agent, Agent::Unknown, "nobody has said: unknown");
    // a record the caller may not read is unseen, whatever it holds
    let bea = me(2);
    let theirs = me_create(&rig.host, &rig.key, "Bea", &bea.write().unwrap(), T0 + 2)
        .await
        .unwrap()
        .person;
    let fault = names_get(&rig.host, &ada, theirs).await.unwrap_err();
    assert_eq!(fault.word(), "record-unseen");
}

async fn five_contacts(rig: &fs_core_objects_kit::Rig) {
    let ada = me(1);
    let grant = ada.write().unwrap();
    for (n, name) in ["Cid", "Ann", "Eve", "Bob", "Dee"].iter().enumerate() {
        rig.host
            .create(
                "Person",
                &[("name".to_owned(), (*name).to_owned())],
                &grant,
                T0 + 1 + i64::try_from(n).unwrap(),
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn names_find_pages_in_name_order_with_an_opaque_cursor() {
    let rig = rig().await;
    five_contacts(&rig).await;
    let ada = me(1);
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..5 {
        let page = names_find(&rig.host, &ada, "", 2, cursor.as_deref())
            .await
            .unwrap();
        assert!(page.rows.len() <= 2);
        seen.extend(page.rows.iter().map(|r| r.name.clone()));
        cursor = page.cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen, ["Ann", "Bob", "Cid", "Dee", "Eve"]);
}

#[tokio::test]
async fn names_find_filters_by_the_text_in_any_case_and_refuses_a_bad_limit_or_cursor() {
    let rig = rig().await;
    five_contacts(&rig).await;
    let ada = me(1);
    let page = names_find(&rig.host, &ada, "bO", 10, None).await.unwrap();
    let names: Vec<_> = page.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Bob"]);
    assert_eq!(
        names_find(&rig.host, &ada, "", 0, None).await.unwrap_err(),
        NamesFault::BadLimit
    );
    assert_eq!(
        names_find(&rig.host, &ada, "", 51, None).await.unwrap_err(),
        NamesFault::BadLimit
    );
    assert_eq!(
        names_find(&rig.host, &ada, "", 5, Some("no separator"))
            .await
            .unwrap_err(),
        NamesFault::BadCursor
    );
}

#[tokio::test]
async fn person_facts_never_says_no_for_what_it_does_not_know() {
    let rig = rig().await;
    let ada = me(1);
    let own = me_create(&rig.host, &rig.key, "Ada", &ada.write().unwrap(), T0 + 1)
        .await
        .unwrap()
        .person;
    assert_eq!(
        fs_module_people::person_facts(&rig.host, &ada, own)
            .await
            .agent,
        Agent::Unknown
    );
    let bea = me(2);
    let theirs = me_create(&rig.host, &rig.key, "Bea", &bea.write().unwrap(), T0 + 2)
        .await
        .unwrap()
        .person;
    // a record the caller cannot read looks like an unknown one
    assert_eq!(
        fs_module_people::person_facts(&rig.host, &ada, theirs)
            .await
            .agent,
        Agent::Unknown
    );
}

async fn contact_with_kind(
    rig: &fs_core_objects_kit::Rig,
    name: &str,
    kind: &str,
    at: i64,
) -> fs_core_objects::ObjectId {
    let ada = me(1);
    let mut values = vec![(fs_module_people::ACTOR_KIND.to_owned(), kind.to_owned())];
    values.push(("name".to_owned(), name.to_owned()));
    rig.host
        .module_write_create("Person", &rig.key, &values, &ada.write().unwrap(), at)
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn person_facts_says_yes_for_kind_ai_and_no_for_kind_person() {
    let rig = rig().await;
    let ada = me(1);
    let bot = contact_with_kind(&rig, "Robo", "ai", T0 + 1).await;
    let human = contact_with_kind(&rig, "Hal", "person", T0 + 2).await;
    let mark = |id| fs_module_people::person_facts(&rig.host, &ada, id);
    assert_eq!(mark(bot).await.agent, Agent::Yes);
    assert_eq!(mark(human).await.agent, Agent::No);
}

/// The one spelling: the sheet writes the field `actorKind` and the names projection lets exactly that field out; the format turns the
/// camel name into the kebab form once, and that form is the one constant of the code (and the column of `word_written`).
#[test]
fn the_names_projection_carries_the_kind_under_the_one_spelling() {
    let sheet = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../commands.toml"),
    )
    .expect("the sheet");
    let kebab: String = "actorKind"
        .chars()
        .flat_map(|c| {
            if c.is_ascii_uppercase() {
                vec!['-', c.to_ascii_lowercase()]
            } else {
                vec![c]
            }
        })
        .collect();
    assert_eq!(kebab, fs_module_people::ACTOR_KIND);
    let projection = sheet
        .split("[projections.names]")
        .nth(1)
        .expect("the names projection");
    assert!(projection.contains("fields = [\"name\", \"actorKind\"]"));
    assert!(sheet.contains("{ name = \"actorKind\","));
    assert!(
        sheet.contains(&format!("\"{}\"", fs_module_people::ACTOR_KIND)),
        "word_written names the kebab form"
    );
}
