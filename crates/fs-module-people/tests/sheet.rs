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
async fn the_sheet_registers_its_kinds() {
    let rig = Rig::open(&folder(), 1_000_000, T0)
        .await
        .expect("the people sheet loads and registers");
    assert_eq!(rig.sheet.module.to_string(), "people");
    let keys: Vec<_> = rig.sheet.kinds.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(keys, ["person", "primary", "ai-seat"]);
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
        let expected = if field == "describes" {
            "computed-column-given"
        } else {
            "field-read-only"
        };
        assert_eq!(refused.code(), expected, "{field}");
    }
}

#[tokio::test]
async fn the_ai_seat_is_data_the_ai_cannot_touch() {
    let rig = Rig::open(&folder(), 1_000_000, T0).await.expect("rig");
    let seat = rig
        .sheet
        .kinds
        .iter()
        .find(|k| k.key.as_str() == "ai-seat")
        .expect("the kind ai-seat is declared");
    let names: Vec<_> = seat.fields.iter().map(|f| f.name.as_str()).collect();
    for gone in ["voucher", "allowedWords", "refusalReasons"] {
        assert!(!names.contains(&gone), "the seat never stores {gone}");
    }
    for needed in ["person", "seat", "description"] {
        assert!(names.contains(&needed), "the seat has the field {needed}");
    }
}

#[tokio::test]
async fn a_generic_create_cannot_name_the_seat_or_the_person_of_an_ai_seat() {
    let rig = Rig::open(&folder(), 1_000_000, T0).await.expect("rig");
    let owner = me(1);
    let grant = owner.write().unwrap();
    let made = rig
        .host
        .create("Person", &name("Ada"), &grant, T0 + 1)
        .await
        .expect("a person record");
    // `person` and `seat` are read only and written only by the module's own words: a generic create that gives them is refused for that reason
    // (the required person is given, so the refusal is not a missing field).
    let given = vec![
        ("person".to_owned(), made.id.to_string()),
        ("seat".to_owned(), "ada-helper".to_owned()),
    ];
    let refused = rig
        .host
        .create("AiSeat", &given, &grant, T0 + 2)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "field-read-only");
}
