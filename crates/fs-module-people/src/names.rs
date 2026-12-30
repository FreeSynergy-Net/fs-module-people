//! The narrow reading of people for neighbour modules: the display name and the agent mark, nothing else (the words `people.names.get`
//! and `people.names.find`).
//!
//! Pattern: Projection - a row carries ONLY the name and the mark derived from the kind; no `describes`, no contacts, no notes, no count
//! of unpublished records. What a caller may read is the host's sight (owner today; the published sight through the projection when the
//! host serves it): these words read through the host with the call they are given, never around it.

use fs_core_objects::ObjectId;
use fs_core_objects_host::{ObjectHost, Refusal};
use fs_core_value::BasicValue as _;
use fs_door_client::Verified;

const PERSON: &str = "Person";
const PAGE: usize = 50;

/// The most records one `names_find` call looks through (the cursor says where the next call goes on).
pub const MAX_NAMES_SCANNED: usize = 1000;
/// The most rows one page of `names_find` holds.
pub const MAX_NAMES_PAGE: usize = 50;

/// Whether the actor of a record is an agent (an AI, a bot, a machine). `Unknown` is never read as a human.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    /// The record says its actor is an AI, a bot or a machine.
    Yes,
    /// The record says its actor is a person.
    No,
    /// Nobody who knows has said.
    Unknown,
}

impl Agent {
    /// The mark of the stored kind word.
    #[must_use]
    pub fn of_kind(kind: &str) -> Self {
        match kind {
            "ai" | "bot" | "machine" => Self::Yes,
            "person" => Self::No,
            _ => Self::Unknown,
        }
    }

    /// The word of the mark in an answer.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }
}

/// One person as a neighbour reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameRow {
    /// The person record.
    pub person: ObjectId,
    /// The display name.
    pub name: String,
    /// The agent mark.
    pub agent: Agent,
}

/// One page of `names_find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamesPage {
    /// The rows of this page, in name order.
    pub rows: Vec<NameRow>,
    /// Where the next call goes on (opaque; hand it back as it is), `None` at the end.
    pub cursor: Option<String>,
}

/// Why a names word did not answer.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NamesFault {
    /// The record has no name (an empty record is unknown, never "no").
    UnknownRecord,
    /// The page size is not between 1 and [`MAX_NAMES_PAGE`].
    BadLimit,
    /// The cursor is not one this word made.
    BadCursor,
    /// The host refused (`record-unseen` for a record the caller may not read, `actor-not-a-person`, ...).
    Host(Refusal),
}

impl NamesFault {
    /// The stable word of the fault.
    #[must_use]
    pub fn word(&self) -> String {
        match self {
            Self::UnknownRecord => "unknown-record".to_owned(),
            Self::BadLimit => "bad-limit".to_owned(),
            Self::BadCursor => "bad-cursor".to_owned(),
            Self::Host(refusal) => refusal.code().to_owned(),
        }
    }
}

impl From<Refusal> for NamesFault {
    fn from(refusal: Refusal) -> Self {
        Self::Host(refusal)
    }
}

/// The stored column of the actor kind, in the form the host shows (kebab). The sheet writes the field in camel case (`actorKind`) and
/// the format turns it into this form once; this is the one place the code names it.
pub const ACTOR_KIND: &str = "actor-kind";

fn value<'a>(row: &'a fs_core_objects_host::RecordRow, name: &str) -> Option<&'a str> {
    row.values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

fn row_of(record: &fs_core_objects_host::RecordRow) -> Option<NameRow> {
    let name = value(record, "name").unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    Some(NameRow {
        person: record.id,
        name: name.to_owned(),
        agent: Agent::of_kind(value(record, ACTOR_KIND).unwrap_or_default()),
    })
}

/// `people.names.get`: the display name and the agent mark of one person record.
///
/// # Errors
/// [`NamesFault::UnknownRecord`] (no name), [`NamesFault::Host`] (`record-unseen`, ...).
pub async fn names_get(
    host: &ObjectHost,
    call: &Verified,
    person: ObjectId,
) -> Result<NameRow, NamesFault> {
    let record = host.get(PERSON, person, call).await?;
    row_of(&record).ok_or(NamesFault::UnknownRecord)
}

/// `people.names.find`: the records whose name holds `text` (any case; empty text matches all), `limit` at most, in name order, after
/// `cursor`. At most [`MAX_NAMES_SCANNED`] records are looked through per call: the cursor then names the last one looked at, so the next
/// call goes on there (a page may be short, never wrong).
///
/// # Errors
/// [`NamesFault::BadLimit`], [`NamesFault::BadCursor`], [`NamesFault::Host`].
pub async fn names_find(
    host: &ObjectHost,
    call: &Verified,
    text: &str,
    limit: usize,
    cursor: Option<&str>,
) -> Result<NamesPage, NamesFault> {
    if limit == 0 || limit > MAX_NAMES_PAGE {
        return Err(NamesFault::BadLimit);
    }
    let after = cursor.map(parse_cursor).transpose()?;
    let wanted = text.to_lowercase();
    let mut rows = Vec::new();
    let mut scanned = 0_usize;
    let mut host_after = None;
    loop {
        let page = host.list(PERSON, call, host_after.as_ref(), PAGE).await?;
        for record in &page.records {
            let key = (record.name.clone(), record.id.canonical());
            if after.as_ref().is_some_and(|a| key <= *a) {
                continue;
            }
            scanned += 1;
            if let Some(row) = row_of(record).filter(|r| r.name.to_lowercase().contains(&wanted)) {
                rows.push(row);
                if rows.len() == limit {
                    return Ok(NamesPage {
                        rows,
                        cursor: Some(show_cursor(&key)),
                    });
                }
            }
            if scanned >= MAX_NAMES_SCANNED {
                return Ok(NamesPage {
                    rows,
                    cursor: Some(show_cursor(&key)),
                });
            }
        }
        match page.next {
            None => return Ok(NamesPage { rows, cursor: None }),
            next => host_after = next,
        }
    }
}

fn show_cursor(key: &(String, String)) -> String {
    format!("{}\u{1f}{}", key.0, key.1)
}

fn parse_cursor(text: &str) -> Result<(String, String), NamesFault> {
    text.split_once('\u{1f}')
        .map(|(name, id)| (name.to_owned(), id.to_owned()))
        .ok_or(NamesFault::BadCursor)
}

/// What the module knows about a person, for the word `person.facts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Whether the actor is an agent. A record this caller cannot read, an empty record and a record without a kind answer `Unknown`,
    /// never `No`.
    pub agent: Agent,
}

/// `person.facts`: the agent mark of one person record. It never says `No` for what it does not know: a record that is absent, unseen or
/// empty answers [`Agent::Unknown`] (the caller cannot tell the cases apart, so nothing leaks about records of others).
pub async fn person_facts(host: &ObjectHost, call: &Verified, person: ObjectId) -> Facts {
    // The mark comes from the kind alone: a readable record without a name still says what it is (K5).
    let agent = match host.get(PERSON, person, call).await {
        Ok(record) => Agent::of_kind(value(&record, ACTOR_KIND).unwrap_or_default()),
        Err(_) => Agent::Unknown,
    };
    Facts { agent }
}
