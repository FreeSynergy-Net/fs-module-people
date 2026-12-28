//! The sheet of the people module on the rig of the kit: the kind registers, a person's record is seen by its owner only, the generic delete does
//! not exist, and the fields that only the module's own words write are refused to a generic write.

use std::path::Path;

use fs_object_kit::{Rig, me};

const T0: i64 = 1_794_823_200_000;

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn name(text: &str) -> Vec<(String, String)> {
    vec![("name".to_owned(), text.to_owned())]
}

#[tokio::test]
async fn the_sheet_registers_its_one_kind() {
    let rig = Rig::open(&folder(), 1_000_000, T0)
        .await
        .expect("the people sheet loads and registers");
    assert_eq!(rig.sheet.module.to_string(), "people");
    let keys: Vec<_> = rig.sheet.kinds.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(keys, ["person"]);
}

#[tokio::test]
async fn a_record_is_seen_by_its_owner_and_not_by_a_stranger() {
    let rig = Rig::open(&folder(), 1_000_000, T0).await.expect("rig");
    let owner = me(1);
    let grant = owner.write().unwrap();
    let made = rig
        .host
        .create("Person", &name("Ada"), &grant, T0 + 1)
        .await
        .expect("the owner creates a record");
    assert!(rig.host.get("Person", made.id, &owner).await.is_ok());
    let seen = rig.host.get("Person", made.id, &me(2)).await.unwrap_err();
    assert_eq!(seen.code(), "record-unseen");
}

// RED ON PURPOSE until the host enforces the sheet policy `absent` for the generic delete: today `delete` is offered by the set
// `records.trash` alone (CI run 52309500444: the generic delete moved the record to the trash). Card for the host owner; this row is the proof.
#[ignore = "host gap: the sheet policy absent is not enforced for the generic delete (card to the host owner)"]
#[tokio::test]
async fn the_generic_delete_does_not_exist() {
    let rig = Rig::open(&folder(), 1_000_000, T0).await.expect("rig");
    let owner = me(1);
    let grant = owner.write().unwrap();
    let made = rig
        .host
        .create("Person", &name("Ada"), &grant, T0 + 1)
        .await
        .expect("create");
    let refused = rig
        .host
        .delete("Person", made.id, made.revision, &grant, T0 + 2)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "word-not-offered");
}

#[tokio::test]
async fn the_fields_only_the_natives_write_are_refused_to_a_generic_create() {
    let rig = Rig::open(&folder(), 1_000_000, T0).await.expect("rig");
    let grant_owner = me(1);
    let grant = grant_owner.write().unwrap();
    for field in ["describes", "actor-kind", "actor-kind-reason", "published"] {
        let mut given = name("Ada");
        given.push((field.to_owned(), "x".to_owned()));
        let refused = rig
            .host
            .create("Person", &given, &grant, T0 + 1)
            .await
            .unwrap_err();
        assert_eq!(refused.code(), "field-read-only", "{field}");
    }
}
