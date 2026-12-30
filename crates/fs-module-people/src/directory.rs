//! The person directory contract: what a directory that mirrors the people of this module must hold, and what it answers.
//!
//! Pattern: Strategy (the directory is a connection, `fs-connection-kanidm`, that implements [`PersonDirectory`] next to the groups
//! directory) + Value Object ([`DirectoryAccount`]). The module says what SHOULD be (the account of a person: its name and whether it is
//! enabled); the connection brings its directory to that state. People decide, the directory never decides. No runtime, no wire, no product
//! knowledge here: ids are the object ids of the core.
//!
//! The account id is the value of the read-only `describes` column and never leaves in a published read: the groups side names people by
//! their person object ids and reaches the account only through this port. Binding an account to an EXISTING person needs that person's
//! confirmation: `apply` then answers [`DirectoryFault::Pending`] and nothing is bound until the person confirmed (a workflow). That
//! confirmation comes from the person's own human-only native in this module, never inferred by the directory.

use std::fmt;
use std::future::Future;

use fs_core_objects::ObjectId;

/// The longest display name of an account, in bytes.
pub const MAX_NAME_BYTES: usize = 256;
/// The longest account id, in bytes.
pub const MAX_ACCOUNT_BYTES: usize = 128;
/// The most people an [`DirectoryFault::Unmapped`] names; the rest is counted, never listed.
pub const MAX_UNMAPPED_LISTED: usize = 64;

/// A character that never belongs in a display name: a control character (newline, NUL) or a bidirectional control (it can reorder
/// what a reader sees) or a line or paragraph separator (U+2028, U+2029: not controls, but they break a line).
fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// An account as a directory should hold it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryAccount {
    id: ObjectId,
    name: String,
    account: String,
    enabled: bool,
}

impl DirectoryAccount {
    /// An account of the person `id`, checked.
    ///
    /// # Errors
    /// [`DirectoryFault::NotPossible`] naming the field: an empty or over-long name, a name with a control or bidirectional control
    /// character, an empty or over-long account id, or an account id with a space or a control character.
    pub fn new(
        id: ObjectId,
        name: &str,
        account: &str,
        enabled: bool,
    ) -> Result<Self, DirectoryFault> {
        if name.trim().is_empty() || name.len() > MAX_NAME_BYTES || name.chars().any(is_unsafe_char)
        {
            return Err(DirectoryFault::NotPossible("name"));
        }
        if account.is_empty()
            || account.len() > MAX_ACCOUNT_BYTES
            || account.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(DirectoryFault::NotPossible("account"));
        }
        Ok(Self {
            id,
            name: name.to_owned(),
            account: account.to_owned(),
            enabled,
        })
    }

    /// The id of the person object.
    #[must_use]
    pub const fn id(&self) -> ObjectId {
        self.id
    }

    /// The display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The account id in the directory (the actor id of the door).
    #[must_use]
    pub fn account(&self) -> &str {
        &self.account
    }

    /// Whether the account may log in.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }
}

/// Why a directory call did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DirectoryFault {
    /// The directory cannot be reached or answers nothing in time.
    Unreachable,
    /// The directory refuses the call (rights, a rule of the directory).
    Refused,
    /// The directory cannot do this call, or the value given is not one a directory can hold (the word names what).
    NotPossible(&'static str),
    /// Everything else was applied; some people have no account in the directory and were left out. At most [`MAX_UNMAPPED_LISTED`]
    /// of them are named (build it with [`DirectoryFault::unmapped`]); `total` counts all of them.
    Unmapped {
        /// The first people left out, at most [`MAX_UNMAPPED_LISTED`].
        listed: Vec<ObjectId>,
        /// How many people were left out in all.
        total: usize,
    },
    /// The account would be bound to an existing person: nothing is bound until that person confirmed (the person is named).
    Pending(ObjectId),
}

impl DirectoryFault {
    /// The fault for the people left out: the first [`MAX_UNMAPPED_LISTED`] are named, the count is the whole.
    #[must_use]
    pub fn unmapped(mut left_out: Vec<ObjectId>) -> Self {
        let total = left_out.len();
        left_out.truncate(MAX_UNMAPPED_LISTED);
        Self::Unmapped {
            listed: left_out,
            total,
        }
    }

    /// The stable word of the fault.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Unreachable => "directory-unreachable",
            Self::Refused => "directory-refused",
            Self::NotPossible(_) => "directory-not-possible",
            Self::Unmapped { .. } => "directory-unmapped",
            Self::Pending(_) => "directory-pending",
        }
    }
}

impl fmt::Display for DirectoryFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

impl std::error::Error for DirectoryFault {}

/// A directory that mirrors the accounts of people. Every call is idempotent; the directory is told the state, never a command sequence.
pub trait PersonDirectory {
    /// Who this directory is: one value per directory, stable across runs and different for two directories of one provider.
    fn directory_id(&self) -> String;

    /// One account by its person id, if the directory holds it.
    fn read(
        &self,
        id: ObjectId,
    ) -> impl Future<Output = Result<Option<DirectoryAccount>, DirectoryFault>> + Send;

    /// Every account the directory holds that this module put there.
    fn list(&self) -> impl Future<Output = Result<Vec<DirectoryAccount>, DirectoryFault>> + Send;

    /// Brings the account in the directory to this state. Binding it to an existing person that did not confirm answers
    /// [`DirectoryFault::Pending`] and binds nothing.
    fn apply(
        &self,
        account: &DirectoryAccount,
    ) -> impl Future<Output = Result<(), DirectoryFault>> + Send;

    /// DISABLES the account of the person (it never unbinds: unbinding is a human-only word of the described actor); disabling an absent
    /// or already disabled account is not an error.
    fn remove(&self, id: ObjectId) -> impl Future<Output = Result<(), DirectoryFault>> + Send;
}
