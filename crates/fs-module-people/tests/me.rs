//! The natives of "me" on the rig of the kit: `me.create` and `person.me.choose` over the host words of the module.

use std::path::Path;

use fs_core_contract::Acting;
use fs_core_object_host::Refusal;
use fs_core_value::BasicValue as _;
use fs_module_people::{MeFault, me_choose, me_create, person_delete};
use fs_object_kit::{Rig, call, me, person, run_call};

const T0: i64 = 1_794_823_200_000;

async fn rig() -> Rig {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Rig::open(&folder, 1_000_000, T0)
        .await
        .expect("the sheet registers")
}

fn value(row: &fs_core_object_host::RecordRow, name: &str) -> Option<String> {
    row.values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
}

#[tokio::test]
async fn me_create_makes_a_record_that_describes_the_caller_and_is_the_primary_one() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let made = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .expect("me.create");
    assert!(made.primary);
    let row = rig.host.get("Person", made.person, &ada).await.unwrap();
    assert_eq!(value(&row, "describes"), Some(person(1).canonical()));
    assert_eq!(value(&row, "published").as_deref(), Some("true"));
    let held = rig.host.list("Primary", &ada, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 1);
    assert_eq!(
        value(&held.records[0], "person"),
        Some(made.person.canonical())
    );
}

#[tokio::test]
async fn a_second_me_create_is_a_second_record_and_not_the_primary_one() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let first = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    let second = me_create(&rig.host, &rig.key, "Ada at work", &grant, T0 + 2)
        .await
        .unwrap();
    assert!(first.primary && !second.primary);
    let held = rig.host.list("Primary", &ada, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 1, "one primary record per owner");
    assert_eq!(
        value(&held.records[0], "person"),
        Some(first.person.canonical())
    );
}

#[tokio::test]
async fn me_choose_rewrites_the_one_primary_record_and_never_makes_a_second() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let first = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    let second = me_create(&rig.host, &rig.key, "Ada at work", &grant, T0 + 2)
        .await
        .unwrap();
    me_choose(&rig.host, &rig.key, second.person, &grant, T0 + 3)
        .await
        .expect("me.choose");
    let held = rig.host.list("Primary", &ada, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 1);
    assert_eq!(
        value(&held.records[0], "person"),
        Some(second.person.canonical())
    );
    assert_ne!(first.person, second.person);
}

#[tokio::test]
async fn me_choose_refuses_a_record_that_does_not_describe_the_caller() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    // a plain contact of Ada: a generic create, it describes nobody
    let contact = rig
        .host
        .create(
            "Person",
            &[("name".to_owned(), "Bob".to_owned())],
            &grant,
            T0 + 2,
        )
        .await
        .unwrap();
    let refused = me_choose(&rig.host, &rig.key, contact.id, &grant, T0 + 3)
        .await
        .unwrap_err();
    assert_eq!(refused, MeFault::NotDescribingYou);
    // the record of another person is not even seen
    let bea = me(2);
    let bea_grant = bea.write().unwrap();
    let hers = me_create(&rig.host, &rig.key, "Bea", &bea_grant, T0 + 4)
        .await
        .unwrap();
    let refused = me_choose(&rig.host, &rig.key, hers.person, &grant, T0 + 5)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
}

#[tokio::test]
async fn only_a_persons_own_hand_may_say_who_it_is() {
    let rig = rig().await;
    let run = run_call(1, Acting::Person, 1);
    let run_grant = run.write().unwrap();
    let refused = me_create(&rig.host, &rig.key, "Ada", &run_grant, T0 + 1)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person", "a person-started run");
    let ai = call(3, Acting::Ai, None, true);
    let ai_grant = ai.write().unwrap();
    let refused = me_create(&rig.host, &rig.key, "Ada", &ai_grant, T0 + 2)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person", "a bot");
}

#[tokio::test]
async fn describes_is_never_a_parameter_and_the_primary_slot_is_not_taken_by_a_generic_create() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let given = [
        ("name".to_owned(), "Ada".to_owned()),
        ("describes".to_owned(), "urn:uuid:other".to_owned()),
    ];
    let refused = rig
        .host
        .module_write_create("Person", &rig.key, &given, &grant, T0 + 1)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "computed-column-given");
    // the slot cannot be taken by a generic create: `person` is required, and read-only for every generic word
    let refused = rig
        .host
        .create("Primary", &[], &grant, T0 + 2)
        .await
        .unwrap_err();
    assert!(matches!(refused, Refusal::MissingField(_)), "{refused:?}");
    let refused = rig
        .host
        .create(
            "Primary",
            &[("person".to_owned(), "urn:uuid:other".to_owned())],
            &grant,
            T0 + 3,
        )
        .await
        .unwrap_err();
    assert!(matches!(refused, Refusal::ReadOnly(_)), "{refused:?}");
}

#[tokio::test]
async fn a_grant_of_one_person_never_points_the_primary_record_at_the_record_of_another() {
    let rig = rig().await;
    let ada = me(1);
    let ada_grant = ada.write().unwrap();
    let hers = me_create(&rig.host, &rig.key, "Ada", &ada_grant, T0 + 1)
        .await
        .unwrap();
    let bea = me(2);
    let bea_grant = bea.write().unwrap();
    let mine = me_create(&rig.host, &rig.key, "Bea", &bea_grant, T0 + 2)
        .await
        .unwrap();
    // Bea's grant names Ada's record: refused, and Bea's primary record still points at her own
    let refused = me_choose(&rig.host, &rig.key, hers.person, &bea_grant, T0 + 3)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
    let held = rig.host.list("Primary", &bea, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 1);
    assert_eq!(
        value(&held.records[0], "person"),
        Some(mine.person.canonical())
    );
}

#[tokio::test]
async fn person_delete_trashes_a_record_but_never_the_primary_one() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let first = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    let second = me_create(&rig.host, &rig.key, "Ada at work", &grant, T0 + 2)
        .await
        .unwrap();
    // the primary record is refused
    let refused = person_delete(
        &rig.host,
        &rig.key,
        first.person,
        revision(&rig, &ada, first.person).await,
        &grant,
        T0 + 3,
    )
    .await
    .unwrap_err();
    assert_eq!(refused, MeFault::IsPrimary);
    // another record of the same actor goes to the trash, and is unseen afterwards
    person_delete(
        &rig.host,
        &rig.key,
        second.person,
        revision(&rig, &ada, second.person).await,
        &grant,
        T0 + 4,
    )
    .await
    .expect("person.delete");
    let gone = rig
        .host
        .get("Person", second.person, &ada)
        .await
        .unwrap_err();
    assert_eq!(gone.code(), "record-unseen");
    // the generic delete stays absent for everyone
    let generic = rig
        .host
        .delete("Person", first.person, 1, &grant, T0 + 5)
        .await
        .unwrap_err();
    assert_eq!(generic.code(), "word-not-offered");
}

#[tokio::test]
async fn person_delete_needs_the_revision_the_person_saw_and_a_persons_own_hand() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    let other = me_create(&rig.host, &rig.key, "Ada at work", &grant, T0 + 2)
        .await
        .unwrap();
    let stale = person_delete(&rig.host, &rig.key, other.person, 99, &grant, T0 + 3)
        .await
        .unwrap_err();
    assert_eq!(stale.word(), "changed");
    let ai = call(3, Acting::Ai, None, true);
    let ai_grant = ai.write().unwrap();
    let refused = person_delete(&rig.host, &rig.key, other.person, 1, &ai_grant, T0 + 4)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person");
}

async fn revision(rig: &Rig, call: &fs_core_door_client::Verified, id: fs_object::ObjectId) -> u64 {
    rig.host.get("Person", id, call).await.unwrap().revision
}

#[tokio::test]
async fn person_delete_of_another_actors_published_record_is_refused_and_the_record_stays_live() {
    let rig = rig().await;
    let ada = me(1);
    let ada_grant = ada.write().unwrap();
    me_create(&rig.host, &rig.key, "Ada", &ada_grant, T0 + 1)
        .await
        .unwrap();
    let bea = me(2);
    let bea_grant = bea.write().unwrap();
    let hers = me_create(&rig.host, &rig.key, "Bea", &bea_grant, T0 + 2)
        .await
        .unwrap();
    // Bea's record is published, so Ada may SEE it; seeing is not owning
    let seen = rig.host.get("Person", hers.person, &ada).await;
    assert!(seen.is_ok(), "a published record is visible to a neighbour");
    let rev = revision(&rig, &bea, hers.person).await;
    let refused = person_delete(&rig.host, &rig.key, hers.person, rev, &ada_grant, T0 + 3)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
    assert!(rig.host.get("Person", hers.person, &bea).await.is_ok());
}

#[tokio::test]
async fn a_machine_seat_may_not_say_who_a_person_is() {
    let rig = rig().await;
    let machine = call(3, Acting::Machine, None, true);
    let grant = machine.write().unwrap();
    let refused = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person");
}

#[tokio::test]
async fn a_generic_update_cannot_change_the_person_a_primary_record_names() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap();
    let other = me_create(&rig.host, &rig.key, "Ada at work", &grant, T0 + 2)
        .await
        .unwrap();
    let held = rig.host.list("Primary", &ada, None, 2).await.unwrap();
    let primary = &held.records[0];
    let refused = rig
        .host
        .update(
            "Primary",
            primary.id,
            primary.revision,
            &[("person".to_owned(), other.person.canonical())],
            &grant,
            T0 + 3,
        )
        .await
        .unwrap_err();
    assert!(matches!(refused, Refusal::ReadOnly(_)), "{refused:?}");
}
