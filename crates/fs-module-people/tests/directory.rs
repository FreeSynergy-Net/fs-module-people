//! Rows of the person directory contract: the checks of an account, the words of the faults, and a fake directory that proves the shape.

use std::future::Future;
use std::sync::Mutex;

use fs_core_objects::ObjectId;
use fs_module_people::{
    DirectoryAccount, DirectoryFault, MAX_ACCOUNT_BYTES, MAX_NAME_BYTES, MAX_UNMAPPED_LISTED,
    PersonDirectory,
};

fn id(n: u8) -> ObjectId {
    ObjectId::from_bytes([n, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 1, 2, 3, 4, 5, 6, 7])
        .expect("a version 7 id")
}

#[test]
fn an_account_is_checked_when_it_is_made() {
    let ok = DirectoryAccount::new(
        id(1),
        "Ada",
        "urn:uuid:01927f00-0000-7000-8000-0000000000a1",
        true,
    )
    .expect("an account");
    assert_eq!((ok.name(), ok.enabled()), ("Ada", true));
    let refused =
        |name: &str, account: &str| DirectoryAccount::new(id(1), name, account, true).unwrap_err();
    assert_eq!(refused("  ", "a1"), DirectoryFault::NotPossible("name"));
    assert_eq!(
        refused(&"n".repeat(MAX_NAME_BYTES + 1), "a1"),
        DirectoryFault::NotPossible("name")
    );
    for bad in [
        "Ada\nBob",
        "Ada\u{0}",
        "Ada\u{202E}Bob",
        "\u{2066}Ada",
        "Ada\u{200F}",
        "Ada\u{2028}Bob",
        "Ada\u{2029}",
    ] {
        assert_eq!(
            refused(bad, "a1"),
            DirectoryFault::NotPossible("name"),
            "{bad:?}"
        );
    }
    assert_eq!(refused("Ada", ""), DirectoryFault::NotPossible("account"));
    assert_eq!(
        refused("Ada", "a b"),
        DirectoryFault::NotPossible("account")
    );
    assert_eq!(
        refused("Ada", "a\u{0}b"),
        DirectoryFault::NotPossible("account")
    );
    assert_eq!(
        refused("Ada", &"a".repeat(MAX_ACCOUNT_BYTES + 1)),
        DirectoryFault::NotPossible("account")
    );
}

#[test]
fn the_words_of_the_faults_are_stable() {
    assert_eq!(DirectoryFault::Unreachable.word(), "directory-unreachable");
    assert_eq!(DirectoryFault::Refused.word(), "directory-refused");
    assert_eq!(
        DirectoryFault::NotPossible("name").word(),
        "directory-not-possible"
    );
    assert_eq!(
        DirectoryFault::unmapped(vec![id(1)]).word(),
        "directory-unmapped"
    );
    assert_eq!(
        DirectoryFault::Pending(id(1)).to_string(),
        "directory-pending"
    );
}

/// A directory in memory: binding an account to a person that has not confirmed answers Pending and binds nothing; remove disables.
struct Fake {
    held: Mutex<Vec<DirectoryAccount>>,
    unconfirmed: ObjectId,
}

impl PersonDirectory for Fake {
    fn directory_id(&self) -> String {
        "fake".to_owned()
    }

    fn read(
        &self,
        id: ObjectId,
    ) -> impl Future<Output = Result<Option<DirectoryAccount>, DirectoryFault>> + Send {
        let found = self
            .held
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id() == id)
            .cloned();
        std::future::ready(Ok(found))
    }

    fn list(&self) -> impl Future<Output = Result<Vec<DirectoryAccount>, DirectoryFault>> + Send {
        std::future::ready(Ok(self.held.lock().unwrap().clone()))
    }

    fn apply(
        &self,
        account: &DirectoryAccount,
    ) -> impl Future<Output = Result<(), DirectoryFault>> + Send {
        if account.id() == self.unconfirmed {
            return std::future::ready(Err(DirectoryFault::Pending(account.id())));
        }
        let mut held = self.held.lock().unwrap();
        held.retain(|a| a.id() != account.id());
        held.push(account.clone());
        std::future::ready(Ok(()))
    }

    fn remove(&self, id: ObjectId) -> impl Future<Output = Result<(), DirectoryFault>> + Send {
        let mut held = self.held.lock().unwrap();
        let outcome = match held.iter().position(|a| a.id() == id) {
            Some(at) => {
                let a = held[at].clone();
                DirectoryAccount::new(a.id(), a.name(), a.account(), false)
                    .map(|off| held[at] = off)
            }
            None => Ok(()),
        };
        std::future::ready(outcome)
    }
}

#[tokio::test]
async fn a_directory_binds_pends_and_disables_without_unbinding() {
    let fake = Fake {
        held: Mutex::new(Vec::new()),
        unconfirmed: id(2),
    };
    let ada = DirectoryAccount::new(id(1), "Ada", "acct-1", true).unwrap();
    let bob = DirectoryAccount::new(id(2), "Bob", "acct-2", true).unwrap();
    fake.apply(&ada).await.unwrap();
    assert_eq!(
        fake.apply(&bob).await.unwrap_err(),
        DirectoryFault::Pending(id(2))
    );
    assert_eq!(
        fake.read(id(2)).await.unwrap(),
        None,
        "nothing is bound until the person confirmed"
    );
    fake.apply(&ada).await.unwrap();
    assert_eq!(fake.list().await.unwrap().len(), 1, "apply is idempotent");
    fake.remove(id(1)).await.unwrap();
    fake.remove(id(9)).await.unwrap();
    let after = fake.read(id(1)).await.unwrap().expect("still bound");
    assert!(!after.enabled(), "remove disables, it never unbinds");
}

/// The list of people left out is bounded: the first ones are named, the count is the whole.
#[test]
fn the_people_left_out_are_listed_up_to_a_bound_and_counted_in_all() {
    let many: Vec<ObjectId> = (0..=u8::MAX).map(id).collect();
    let fault = DirectoryFault::unmapped(many);
    match fault {
        DirectoryFault::Unmapped { listed, total } => {
            assert_eq!(listed.len(), MAX_UNMAPPED_LISTED);
            assert_eq!(total, 256);
            assert_eq!(listed[0], id(0));
        }
        other => panic!("not unmapped: {other:?}"),
    }
    let few = DirectoryFault::unmapped(vec![id(1), id(2)]);
    assert_eq!(
        few,
        DirectoryFault::Unmapped {
            listed: vec![id(1), id(2)],
            total: 2
        }
    );
}
