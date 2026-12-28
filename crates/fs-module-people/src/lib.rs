//! The people module on the core object host: the contact records of persons and AI actors.
//!
//! Pattern: Template method over the shared host – the host serves what the sheet (`commands.toml` at the root of the repo) declares; the
//! module answers only the words that are its own (the natives, slice B). The directory contract is the port the accounts connection
//! implements.

mod directory;

pub use directory::{
    DirectoryAccount, DirectoryFault, MAX_ACCOUNT_BYTES, MAX_NAME_BYTES, PersonDirectory,
};
