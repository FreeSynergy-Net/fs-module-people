//! Shared by the rows of the natives: the rig of the sheet and the readers of a record.

use std::path::Path;

use fs_core_objects_kit::Rig;

pub const T0: i64 = 1_794_823_200_000;

pub async fn rig() -> Rig {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Rig::open(&folder, 1_000_000, T0)
        .await
        .expect("the sheet registers")
}
