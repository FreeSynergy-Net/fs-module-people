//! The native `actor.kind.change`: a person says that a contact is really another kind of actor (an AI, a bot, a machine), without
//! writing the contact's record.
//!
//! Pattern: Request/Confirm - the word writes two records the CALLER owns and never a foreign one: the overlay of the caller's own view
//! ("I hold that this actor is kind K, reason R", shown to the caller at once) and a request to the owner of the target record to change
//! its mark. The two writes are independent: the overlay stands alone (it is the caller's own view and needs nobody's answer); the request
//! may fail after it, and a repeated call rewrites both. Only that owner's confirmation (his own hand through the normal owner write) changes the record itself. The overlay never
//! travels as the target's own value.

use fs_door_client::WriteGrant;

use fs_core_objects::ObjectId;
use fs_core_objects_host::{ModuleKey, ObjectHost};
use fs_core_value::BasicValue as _;

use crate::MeFault;

const PERSON: &str = "Person";
const VIEW: &str = "ActorView";
const REQUEST: &str = "KindRequest";

/// The kinds of actor a person may hold a contact to be.
pub const ACTOR_KINDS: [&str; 4] = ["person", "ai", "bot", "machine"];
/// The longest reason, in bytes.
pub const MAX_REASON_BYTES: usize = 500;
/// How many of the caller's own records of one kind are looked through to find the open one of a target (a person holds far fewer open
/// requests); a longer list is refused, never cut: a cut list would hide the open request and make a second one.
pub const MAX_OPEN_RECORDS: usize = 200;
const PAGE: usize = 50;

/// What `actor.kind.change` made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindChanged {
    /// The overlay record of the caller's own view.
    pub view: ObjectId,
    /// The request to the owner of the target record.
    pub request: ObjectId,
    /// Whether an earlier open request of the caller for this target was replaced.
    pub replaced: bool,
}

/// `actor.kind.change`: the caller holds that the actor of the record `target` is of `kind`, for `reason`.
///
/// One open request per (caller, target): the newest replaces the older one. The record of the target is never written.
///
/// # Errors
/// [`MeFault::UnknownKind`], [`MeFault::ReasonRequired`], [`MeFault::ReasonTooLong`], [`MeFault::DescribesYou`], [`MeFault::TooManyOpen`] (more than [`MAX_OPEN_RECORDS`] open records of the caller: refused, never cut; the caller is the actor the
/// record describes: nobody changes their own kind this way); [`MeFault::Host`]: `actor-not-a-person` (a run, an AI, a bot, a machine, a
/// delegated call), `record-unseen` (absent, trashed, not visible to the caller), `changed`.
pub async fn actor_kind_change(
    host: &ObjectHost,
    key: &ModuleKey,
    target: ObjectId,
    kind: &str,
    reason: &str,
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<KindChanged, MeFault> {
    if !ACTOR_KINDS.contains(&kind) {
        return Err(MeFault::UnknownKind);
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(MeFault::ReasonRequired);
    }
    if reason.len() > MAX_REASON_BYTES {
        return Err(MeFault::ReasonTooLong);
    }
    let call = grant.call();
    let row = host.get(PERSON, target, call).await?;
    let mine = call.stamp().caller().canonical();
    let describes = row
        .values
        .iter()
        .find(|(name, _)| name == "describes")
        .map(|(_, value)| value.as_str());
    if describes == Some(mine.as_str()) {
        return Err(MeFault::DescribesYou);
    }
    let given = vec![
        ("target".to_owned(), target.canonical()),
        ("kind".to_owned(), kind.to_owned()),
        ("reason".to_owned(), reason.to_owned()),
    ];
    let view = upsert(host, key, VIEW, target, &given, grant, now).await?;
    let (request, replaced) = upsert(host, key, REQUEST, target, &given, grant, now).await?;
    Ok(KindChanged {
        view: view.0,
        request,
        replaced,
    })
}

/// Writes the record of `kind_name` for `target`: the open one of the caller is rewritten, else one is made.
async fn upsert(
    host: &ObjectHost,
    key: &ModuleKey,
    kind_name: &str,
    target: ObjectId,
    given: &[(String, String)],
    grant: &WriteGrant<'_>,
    now: i64,
) -> Result<(ObjectId, bool), MeFault> {
    let call = grant.call();
    let wanted = target.canonical();
    let mut seen = 0_usize;
    let mut after = None;
    let open = loop {
        let page = host.list(kind_name, call, after.as_ref(), PAGE).await?;
        seen += page.records.len();
        let found = page
            .records
            .into_iter()
            .find(|record| {
                record
                    .values
                    .iter()
                    .any(|(name, value)| name == "target" && *value == wanted)
            })
            .map(|record| (record.id, record.revision));
        if found.is_some() {
            break found;
        }
        match page.next {
            None => break None,
            Some(_) if seen >= MAX_OPEN_RECORDS => return Err(MeFault::TooManyOpen),
            next => after = next,
        }
    };
    match open {
        Some((id, revision)) => {
            host.module_write_update(kind_name, id, key, revision, given, grant, now)
                .await?;
            Ok((id, true))
        }
        None => {
            let made = host
                .module_write_create(kind_name, key, given, grant, now)
                .await?;
            Ok((made.id, false))
        }
    }
}
