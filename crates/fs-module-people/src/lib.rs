//! The people module on the core object host: the contact records of persons and AI actors.
//!
//! Pattern: Template method over the shared host – the host serves what the sheet (`commands.toml` at the root of the repo) declares; the
//! module answers only the words that are its own (the natives, slice B). The directory contract is the port the accounts connection
//! implements.

mod directory;
mod kind_change;
mod me;
mod names;

pub use directory::{
    DirectoryAccount, DirectoryFault, MAX_ACCOUNT_BYTES, MAX_NAME_BYTES, MAX_UNMAPPED_LISTED,
    PersonDirectory,
};
pub use kind_change::{
    ACTOR_KINDS, KindChanged, MAX_OPEN_RECORDS, MAX_REASON_BYTES, actor_kind_change,
};
pub use me::{MeCreated, MeFault, me_choose, me_create, person_delete, person_publish};
pub use names::{
    ACTOR_KIND, Agent, Facts, MAX_NAMES_PAGE, MAX_NAMES_SCANNED, NameRow, NamesFault, NamesPage,
    names_find, names_get, person_facts,
};
