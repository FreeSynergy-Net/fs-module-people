//! Shared by the rows of the natives: the rig of the sheet and the readers of a record.

use std::path::Path;

use fs_object_kit::Rig;

pub const T0: i64 = 1_794_823_200_000;

pub async fn rig() -> Rig {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Rig::open(&folder, 1_000_000, T0)
        .await
        .expect("the sheet registers")
}

pub fn value(row: &fs_core_object_host::RecordRow, name: &str) -> Option<String> {
    row.values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
}
