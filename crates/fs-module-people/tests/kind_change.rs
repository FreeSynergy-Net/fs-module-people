//! The native `actor.kind.change` on the rig of the kit: the caller's own overlay and the request to the owner, never a write to the
//! record of the target.

mod common;

use common::{T0, rig};
use fs_connection_local_contract::Acting;
use fs_core_objects_kit::{call, me};
use fs_core_value::BasicValue as _;
use fs_module_people::{MeFault, actor_kind_change, me_create};

fn value(row: &fs_core_objects_host::RecordRow, name: &str) -> Option<String> {
    row.values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
}

/// A contact of Ada's own (a generic create: it describes nobody) that she holds to be another kind of actor.
async fn ada_contact(rig: &fs_core_objects_kit::Rig) -> fs_core_objects::ObjectId {
    let ada = me(1);
    rig.host
        .create(
            "Person",
            &[("name".to_owned(), "Helper".to_owned())],
            &ada.write().unwrap(),
            T0 + 1,
        )
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn a_kind_change_writes_the_callers_overlay_and_a_request_and_never_the_target() {
    let rig = rig().await;
    let target = ada_contact(&rig).await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let made = actor_kind_change(
        &rig.host,
        &rig.key,
        target,
        "ai",
        "it answers in seconds",
        &grant,
        T0 + 5,
    )
    .await
    .expect("actor.kind.change");
    assert!(!made.replaced);
    let view = rig.host.get("ActorView", made.view, &ada).await.unwrap();
    assert_eq!(value(&view, "target"), Some(target.canonical()));
    assert_eq!(value(&view, "kind").as_deref(), Some("ai"));
    let request = rig
        .host
        .get("KindRequest", made.request, &ada)
        .await
        .unwrap();
    assert_eq!(
        value(&request, "reason").as_deref(),
        Some("it answers in seconds")
    );
    // the record of the target is untouched: its owner still reads no kind mark
    let row = rig.host.get("Person", target, &ada).await.unwrap();
    assert_ne!(
        value(&row, fs_module_people::ACTOR_KIND).as_deref(),
        Some("ai")
    );
    assert_eq!(row.revision, 1, "the target record was not written");
}

#[tokio::test]
async fn the_newest_request_for_a_target_replaces_the_open_one() {
    let rig = rig().await;
    let target = ada_contact(&rig).await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let first = actor_kind_change(&rig.host, &rig.key, target, "ai", "first", &grant, T0 + 5)
        .await
        .unwrap();
    let second = actor_kind_change(&rig.host, &rig.key, target, "bot", "second", &grant, T0 + 6)
        .await
        .unwrap();
    assert!(second.replaced);
    assert_eq!((first.view, first.request), (second.view, second.request));
    let held = rig.host.list("KindRequest", &ada, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 1, "one open request per target");
    assert_eq!(value(&held.records[0], "kind").as_deref(), Some("bot"));
    assert_eq!(value(&held.records[0], "reason").as_deref(), Some("second"));
}

#[tokio::test]
async fn the_described_actor_cannot_change_its_own_kind() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let own = me_create(&rig.host, &rig.key, "Ada", &grant, T0 + 1)
        .await
        .unwrap()
        .person;
    let refused = actor_kind_change(&rig.host, &rig.key, own, "ai", "why", &grant, T0 + 5)
        .await
        .unwrap_err();
    assert_eq!(refused, MeFault::DescribesYou);
}

#[tokio::test]
async fn the_kind_and_the_reason_are_checked_before_anything_is_written() {
    let rig = rig().await;
    let target = ada_contact(&rig).await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    for (kind, reason, fault) in [
        ("wizard", "x", MeFault::UnknownKind),
        ("ai", "  ", MeFault::ReasonRequired),
        ("ai", &"x".repeat(501), MeFault::ReasonTooLong),
    ] {
        let refused = actor_kind_change(&rig.host, &rig.key, target, kind, reason, &grant, T0 + 5)
            .await
            .unwrap_err();
        assert_eq!(refused, fault);
    }
    let held = rig.host.list("KindRequest", &ada, None, 10).await.unwrap();
    assert_eq!(held.records.len(), 0);
}

#[tokio::test]
async fn a_machine_seat_and_an_unseen_record_are_refused() {
    let rig = rig().await;
    let target = ada_contact(&rig).await;
    let machine = call(3, Acting::Machine, None, true);
    let refused = actor_kind_change(
        &rig.host,
        &rig.key,
        target,
        "ai",
        "why",
        &machine.write().unwrap(),
        T0 + 5,
    )
    .await
    .unwrap_err();
    assert_eq!(refused.word(), "actor-not-a-person");
    let ada = me(1);
    let nowhere = fs_core_objects::ObjectId::from_bytes([
        9, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 1, 2, 3, 4, 5, 6, 7,
    ])
    .unwrap();
    let refused = actor_kind_change(
        &rig.host,
        &rig.key,
        nowhere,
        "ai",
        "why",
        &ada.write().unwrap(),
        T0 + 6,
    )
    .await
    .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
    // a record of another person is unseen too (the sight of published records for a neighbour's get is a host card)
    let bea = me(2);
    let theirs = me_create(&rig.host, &rig.key, "Bea", &bea.write().unwrap(), T0 + 7)
        .await
        .unwrap()
        .person;
    let refused = actor_kind_change(
        &rig.host,
        &rig.key,
        theirs,
        "ai",
        "why",
        &ada.write().unwrap(),
        T0 + 8,
    )
    .await
    .unwrap_err();
    assert_eq!(refused.word(), "record-unseen");
}

#[tokio::test]
async fn a_list_longer_than_the_bound_is_refused_and_never_cut() {
    let rig = rig().await;
    let ada = me(1);
    let grant = ada.write().unwrap();
    let mut targets = Vec::new();
    for n in 0..fs_module_people::MAX_OPEN_RECORDS + 2 {
        let made = rig
            .host
            .create(
                "Person",
                &[("name".to_owned(), format!("Contact {n}"))],
                &grant,
                T0 + 1,
            )
            .await
            .unwrap();
        targets.push(made.id);
    }
    let mut refused = None;
    for target in &targets {
        match actor_kind_change(&rig.host, &rig.key, *target, "ai", "why", &grant, T0 + 5).await {
            Ok(_) => {}
            Err(fault) => {
                refused = Some(fault);
                break;
            }
        }
    }
    assert_eq!(refused, Some(MeFault::TooManyOpen));
    // the first target still has exactly its one open request: nothing was duplicated by a cut list
    let again = actor_kind_change(
        &rig.host,
        &rig.key,
        targets[0],
        "bot",
        "later",
        &grant,
        T0 + 6,
    )
    .await
    .unwrap();
    assert!(again.replaced);
}
