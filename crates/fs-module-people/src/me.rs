//! The natives of "me": `me.create` and `person.me.choose`, written over the host words of the module (`module_write_*`, behind the module key).
//!
//! Pattern: Template method over the shared host – the host serves the generic words; these two are the module's own, human-only words.
//! The person's own hand only: a run, an AI seat, a bot and a machine are refused by the host (`actor-not-a-person`). `describes` is filled
//! by the host from the stamp (never a parameter), the primary record is the one `one_per_owner` record of the kind `primary`.

use std::fmt;

use fs_core_objects::ObjectId;
use fs_core_objects_host::{ModuleKey, ObjectHost, Refusal};
use fs_core_value::BasicValue as _;
use fs_door_client::WriteGrant;

const PERSON: &str = "Person";
const PRIMARY: &str = "Primary";

/// Why a native of "me" did not do what was asked.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeFault {
    /// The host refused (its code word names why: `actor-not-a-person`, `record-unseen`, `changed`, ...).
    Host(Refusal),
    /// The record does not describe the caller's actor: only a record that describes you can become your primary one.
    NotDescribingYou,
    /// The record is the primary one of the caller: choose another first.
    IsPrimary,
    /// The kind is not one a person may hold a contact to be (`person`, `ai`, `bot`, `machine`).
    UnknownKind,
    /// A kind change needs its reason.
    ReasonRequired,
    /// The reason is longer than the bound.
    ReasonTooLong,
    /// The caller holds too many open kind records to look through them all (see `MAX_OPEN_RECORDS`): refused, never cut.
    TooManyOpen,
    /// The record describes the caller's own actor: nobody changes their own kind this way.
    DescribesYou,
}

impl MeFault {
    /// The stable word of the fault.
    #[must_use]
    pub fn word(&self) -> String {
        match self {
            Self::Host(refusal) => refusal.code().to_owned(),
            Self::NotDescribingYou => "not-describing-you".to_owned(),
            Self::IsPrimary => "is-primary".to_owned(),
            Self::UnknownKind => "unknown-kind".to_owned(),
            Self::ReasonRequired => "reason-required".to_owned(),
            Self::ReasonTooLong => "reason-too-long".to_owned(),
            Self::DescribesYou => "describes-you".to_owned(),
            Self::TooManyOpen => "too-many-open".to_owned(),
        }
    }
}

impl fmt::Display for MeFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.word())
    }
}

impl std::error::Error for MeFault {}

impl From<Refusal> for MeFault {
    fn from(refusal: Refusal) -> Self {
        Self::Host(refusal)
    }
}

/// What `me.create` made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeCreated {
    /// The new person record (it describes the caller's actor).
    pub person: ObjectId,
    /// Whether it became the primary record (the first one of the actor does; a later one does not, `person.me.choose` moves the pointer).
    pub primary: bool,
}

/// `me.create`: makes a person record that describes the caller's actor (the host fills `describes` from the stamp) and published, and
/// makes it the primary record when the actor has none yet. Two units, in this order: the record first, then the pointer; a failure between
/// them leaves a person record that describes the actor and is not primary, which `person.me.choose` repairs (never a primary record that
/// points at nothing).
///
/// # Errors
/// [`MeFault::Host`]: `actor-not-a-person` for a run, an AI, a bot, a machine or a delegated call, `module-key-wrong`, and the refusals of
/// the generic create (an empty or over-long name).
pub async fn me_create(
    host: &ObjectHost,
    key: &ModuleKey,
    name: &str,
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<MeCreated, MeFault> {
    let given = vec![
        ("name".to_owned(), name.to_owned()),
        ("published".to_owned(), "true".to_owned()),
    ];
    let made = host
        .module_write_create(PERSON, key, &given, grant, now)
        .await?;
    let pointer = vec![("person".to_owned(), made.id.canonical())];
    let primary = match host
        .module_write_create(PRIMARY, key, &pointer, grant, now)
        .await
    {
        Ok(_) => true,
        Err(Refusal::OnePerOwnerTaken) => false,
        Err(other) => return Err(other.into()),
    };
    Ok(MeCreated {
        person: made.id,
        primary,
    })
}

/// `person.me.choose`: makes the record `person` the primary record of the caller's actor. The record must describe the caller's actor (so
/// a stranger's record, or a contact that describes nobody, is refused) and be live. The one primary record is REWRITTEN, never a second made.
///
/// # Errors
/// [`MeFault::NotDescribingYou`]; [`MeFault::Host`]: `record-unseen` (absent, trashed, another's), `actor-not-a-person`, `changed`.
pub async fn me_choose(
    host: &ObjectHost,
    key: &ModuleKey,
    person: ObjectId,
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<(), MeFault> {
    // ONE call: the checks and the writes use the call of the grant, so a grant of one person never writes for another's record
    let call = grant.call();
    let row = host.get(PERSON, person, call).await?;
    let mine = call.stamp().caller().canonical();
    let describes = row
        .values
        .iter()
        .find(|(name, _)| name == "describes")
        .map(|(_, value)| value.as_str());
    if describes != Some(mine.as_str()) {
        return Err(MeFault::NotDescribingYou);
    }
    let pointer = vec![("person".to_owned(), person.canonical())];
    let held = host.list(PRIMARY, call, None, 2).await?;
    match held.records.first() {
        Some(primary) => {
            host.module_write_update(
                PRIMARY,
                primary.id,
                key,
                primary.revision,
                &pointer,
                grant,
                now,
            )
            .await?;
        }
        None => {
            host.module_write_create(PRIMARY, key, &pointer, grant, now)
                .await?;
        }
    }
    Ok(())
}

/// `person.delete`: moves the person record `person` to the trash, under the revision `expect` the person saw. The ONLY way a person
/// record enters the trash (the generic delete is absent for the kind). The record the primary pointer names is refused: a person says
/// who they are again (`person.me.choose`) before the old record may go. The check and the trash are two steps: a `person.me.choose` in
/// between can point the primary record at the record being trashed; with the reference rule `on_gone = "clear"` that reads as "no primary"
/// (the person chooses again), which is recoverable, never a pointer that works on a trashed record.
///
/// # Errors
/// [`MeFault::IsPrimary`]; [`MeFault::Host`]: `record-unseen` (absent, trashed, another's), `actor-not-a-person`, `changed`.
pub async fn person_delete(
    host: &ObjectHost,
    key: &ModuleKey,
    person: ObjectId,
    expect: u64,
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<(), MeFault> {
    let call = grant.call();
    host.get(PERSON, person, call).await?;
    let held = host.list(PRIMARY, call, None, 2).await?;
    let wanted = person.canonical();
    let is_primary = held
        .records
        .iter()
        .any(|r| r.values.iter().any(|(n, v)| n == "person" && *v == wanted));
    if is_primary {
        return Err(MeFault::IsPrimary);
    }
    host.module_write_trash(PERSON, person, key, expect, grant, now)
        .await?;
    Ok(())
}

/// `person.publish`: sets whether the person record `person` is published (read by the neighbour modules through the names words). The
/// owner's own hand only: the host refuses a run, an AI, a bot and a machine, and a record of another person is unseen. The record is read
/// first and rewritten under the revision that was read, so a change in between answers `changed` instead of overwriting it.
///
/// # Errors
/// [`MeFault::Host`]: `record-unseen` (absent, trashed, another's), `actor-not-a-person`, `changed`.
pub async fn person_publish(
    host: &ObjectHost,
    key: &ModuleKey,
    person: ObjectId,
    published: bool,
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<(), MeFault> {
    let call = grant.call();
    let row = host.get(PERSON, person, call).await?;
    let given = vec![("published".to_owned(), published.to_string())];
    host.module_write_update(PERSON, person, key, row.revision, &given, grant, now)
        .await?;
    Ok(())
}
