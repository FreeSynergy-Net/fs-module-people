//! The native `person.publish` on the rig of the kit: the owner's own hand sets whether a contact record is published.

mod common;

use common::{T0, rig};
use fs_connection_local_contract::Acting;
use fs_core_objects_kit::{call, me};
use fs_module_people::{me_create, person_publish};

fn flag(row: &fs_core_objects_host::RecordRow) -> Option<String> {
    row.values
        .iter()
        .find(|(n, _)| n == "published")
        .map(|(_, v)| v.clone())
}

#[tokio::test]
async fn the_owner_hides_and_publishes_again_and_the_mark_follows() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let record = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap()
        .person;
    let before = rig.host.get("Person", record, &ada).await.unwrap();
    assert_eq!(flag(&before).as_deref(), Some("1"));
    person_publish(&rig.host, &rig.key, record, false, &grant, T0 + 2)
        .await
        .expect("hide");
    let hidden = rig.host.get("Person", record, &ada).await.unwrap();
    assert_ne!(flag(&hidden), flag(&before));
    assert!(hidden.revision > before.revision);
    person_publish(&rig.host, &rig.key, record, true, &grant, T0 + 3)
        .await
        .expect("publish");
    let again = rig.host.get("Person", record, &ada).await.unwrap();
    assert_eq!(flag(&again), flag(&before));
}

#[tokio::test]
async fn a_stranger_and_a_machine_cannot_publish_a_record() {
    let rig = rig().await;
    let ada = me(1);
    let record = me_create(&rig.host, &rig.key, "Ada", &ada.write().unwrap(), T0 + 1)
        .await
        .unwrap()
        .person;
    let bea = me(2);
    let stranger = person_publish(
        &rig.host,
        &rig.key,
        record,
        false,
        &bea.write().unwrap(),
        T0 + 2,
    )
    .await
    .unwrap_err();
    assert_eq!(stranger.word(), "record-unseen");
    let machine = call(3, Acting::Machine, None, true);
    let refused = person_publish(
        &rig.host,
        &rig.key,
        record,
        false,
        &machine.write().unwrap(),
        T0 + 3,
    )
    .await
    .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person");
    let row = rig.host.get("Person", record, &ada).await.unwrap();
    assert_eq!(flag(&row).as_deref(), Some("1"), "nothing changed");
}
