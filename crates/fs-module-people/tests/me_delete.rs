//! The native `person.delete` on the rig of the kit.

mod common;

use common::{T0, rig};
use fs_connection_local_contract::Acting;
use fs_core_objects_kit::{Rig, call, me};
use fs_module_people::{MeFault, me_create, person_delete};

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

async fn revision(
    rig: &Rig,
    call: &fs_door_client::Verified,
    id: fs_core_objects::ObjectId,
) -> u64 {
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
    let rev = revision(&rig, &bea, hers.person).await;
    let refused = person_delete(&rig.host, &rig.key, hers.person, rev, &ada_grant, T0 + 3)
        .await
        .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
    assert!(rig.host.get("Person", hers.person, &bea).await.is_ok());
}
