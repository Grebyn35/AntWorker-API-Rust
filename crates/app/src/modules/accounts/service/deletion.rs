//! Deleting an account across every module, through their personal data contracts (ADR-0016, ADR-0031,
//! the accounts spec's "Deleting an account"), and the operator's deletion of the account that
//! holds an address, which the binary's subcommand `delete-account` runs (ADR-0271, the accounts
//! spec's "The operator's deletion").

use std::sync::Arc;

use platform::{
    authn::Erasure,
    db::{Database, UnitOfWork},
    errors::Internal,
    personal_data::{ErasureError, PersonalData},
    types::{EmailAddress, Timestamp, UserId, WorkspaceId},
};

use crate::modules::{
    access,
    accounts::{
        error::AccountsError,
        model::DisplayName,
        repo::{self, NO_WAIT, exports},
    },
};

/// What deleting an account came to, which `auth` answers with codes of its own (AUTH-023).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The account is deleted, once the unit of work commits, or was, by another deletion that
    /// committed while this one waited for it (ACCOUNTS-019).
    Deleted,
    /// The user owns workspaces that have another member, so nothing was erased (ACCOUNTS-012).
    OwnsSharedWorkspace {
        /// Which, in the order of their IDs.
        workspaces: Vec<WorkspaceId>,
    },
    /// A request of the user's changed their account while the deletion ran, so the unit of
    /// work rolls back (ACCOUNTS-016).
    AccountChanged,
}

/// Every module's personal data contract, in the order a deletion runs them, the contract of
/// `accounts` last.
pub(crate) struct Deletion {
    contracts: Vec<Arc<dyn PersonalData>>,
}

impl Deletion {
    /// The deletion that runs `contracts`, in their order, which the composition root registers,
    /// the contract of `accounts` last.
    pub(crate) fn new(contracts: Vec<Arc<dyn PersonalData>>) -> Self {
        Self { contracts }
    }

    /// Deletes the account that `erasure` names in `uow`, the unit of work of `auth` that
    /// confirmed the user's own deletion (AUTH-023), or of the operator's deletion
    /// ([`delete_for_operator`]): it first holds the user's row against every other change of
    /// it, `FOR NO KEY UPDATE`, then `access` locks their memberships and refuses while a
    /// workspace they own has another member, then it locks their exports, waiting at most a
    /// millisecond for one that a job holds, then each contract erases its part (ACCOUNTS-012 to
    /// ACCOUNTS-016, the accounts spec's "Deleting an account").
    pub(crate) async fn delete(
        &self,
        uow: &mut UnitOfWork,
        erasure: &Erasure,
    ) -> Result<Outcome, AccountsError> {
        if !repo::hold(uow, erasure.user_id()).await? {
            // Another deletion of the account committed while this one waited for it.
            return Ok(Outcome::Deleted);
        }
        let memberships: access::Erasable = access::erasable(uow, erasure).await?;
        if !memberships.allows() {
            return Ok(Outcome::OwnsSharedWorkspace {
                workspaces: memberships.shared_owned,
            });
        }
        // A running job of an export of theirs holds its export's row from its first statement
        // after the one that sets its isolation level, and the user's `FOR KEY SHARE` once it has
        // inserted a row that names them, until it commits what names them; the deletion refuses
        // at once rather than waiting for it (ACCOUNTS-016). A lock that times out ends the unit
        // of work, so nothing follows it.
        uow.wait_for_locks_at_most(NO_WAIT).await?;
        if !exports::hold_all(uow, erasure.user_id()).await? {
            return Ok(Outcome::AccountChanged);
        }
        uow.wait_for_locks_as_before().await?;
        for contract in &self.contracts {
            match contract.erase(uow, erasure).await {
                Ok(()) => {}
                Err(ErasureError::Interrupted) => return Ok(Outcome::AccountChanged),
                Err(ErasureError::Internal(error)) => return Err(error.into()),
            }
        }
        Ok(Outcome::Deleted)
    }
}

/// Which step of the operator's deletion runs (ACCOUNTS-039, ACCOUNTS-040).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Showing what the deletion would delete, which changes nothing.
    Show,
    /// Deleting the account.
    Delete,
}

/// What the operator's deletion of the account that holds an address found, or did
/// (ACCOUNTS-039 to ACCOUNTS-041).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OperatorDeletion {
    /// What the deletion would delete, at [`Step::Show`], which changed nothing.
    Shown(Shown),
    /// The account is deleted, at [`Step::Delete`].
    Deleted(Deleted),
    /// No account holds the address.
    NoAccount,
    /// The user owns `workspaces`, which have another member, and refuse the deletion
    /// (ACCOUNTS-012, ACCOUNTS-041).
    OwnsSharedWorkspaces {
        /// Which, in the order of their IDs.
        workspaces: Vec<WorkspaceId>,
    },
    /// Another transaction, such as a request of the user's or a job, held what the deletion
    /// deletes, or a request of the user's added a membership while it ran, which interrupted it
    /// (ACCOUNTS-016).
    AccountChanged,
}

/// What the operator's deletion would delete (ACCOUNTS-040).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    /// The user.
    pub(crate) user: UserId,
    /// The account's name.
    pub(crate) name: DisplayName,
    /// When the account was created.
    pub(crate) created_at: Timestamp,
    /// How many workspaces whose only member is the user the deletion would delete.
    pub(crate) sole: usize,
    /// How many workspaces that another member owns the user would leave.
    pub(crate) joined: usize,
}

/// What the operator's deletion deleted (ACCOUNTS-039).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Deleted {
    /// The user whose account it deleted.
    pub(crate) user: UserId,
    /// How many workspaces whose only member was the user it deleted.
    pub(crate) sole: usize,
    /// How many workspaces that another member owns the user left.
    pub(crate) joined: usize,
}

/// The operator's deletion of the account that holds `email`, on `database`, through `deletion`,
/// which the binary's subcommand `delete-account` runs once the operator has checked that the
/// person who asks owns the address: at [`Step::Show`], what it would delete, in a unit of work
/// that ends with nothing written, and at [`Step::Delete`], the deletion, which commits
/// (ACCOUNTS-039 to ACCOUNTS-041, ADR-0271). Each step holds the user's row, through
/// [`holder_for_update`](super::holder_for_update), and then their memberships, through
/// `access::erasable`, the deletion's own first two locks, so it takes turns with the user's own
/// requests (DATA-20).
pub(crate) async fn delete_for_operator(
    database: &Database,
    deletion: &Deletion,
    email: &EmailAddress,
    step: Step,
) -> Result<OperatorDeletion, Internal> {
    operate(database, deletion, email, step)
        .await
        .map_err(|error| match error {
            AccountsError::Internal(error) => error,
            other => Internal::new(other),
        })
}

/// [`delete_for_operator`], whose steps report `accounts`' errors, which are only ever internal
/// here.
async fn operate(
    database: &Database,
    deletion: &Deletion,
    email: &EmailAddress,
    step: Step,
) -> Result<OperatorDeletion, AccountsError> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the operator's subcommand acts for no request and no job (ARCH-14)"
    )]
    let mut uow = database.for_operator().await?;
    // The user's row first, as the deletion's first step holds it: an account that a deletion
    // took, or that changed its address, while the lock waited holds the address no more.
    let Some((user, _)) = super::holder_for_update(&mut uow, email).await? else {
        return Ok(OperatorDeletion::NoAccount);
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the operator's deletion deletes an account that no proof names (the accounts \
                  spec's \"The operator's deletion\")"
    )]
    let erasure = Erasure::operator(user);
    // What it counts are the memberships that this read locks: one that a request of the user's
    // commits once it has passed, such as a workspace's that they create, the deletion takes
    // uncounted, since its contract of `workspaces` reads them again.
    let memberships: access::Erasable = access::erasable(&mut uow, &erasure).await?;
    if !memberships.allows() {
        return Ok(OperatorDeletion::OwnsSharedWorkspaces {
            workspaces: memberships.shared_owned,
        });
    }
    let (sole, joined) = (memberships.sole, memberships.joined);
    match step {
        Step::Show => {
            let (name, created_at) = repo::created(&mut uow, user)
                .await?
                .ok_or_else(|| Internal::new("the user whose row the step holds doesn't exist"))?;
            // The unit of work ends with nothing written, as it goes.
            Ok(OperatorDeletion::Shown(Shown {
                user,
                name,
                created_at,
                sole,
                joined,
            }))
        }
        Step::Delete => match deletion.delete(&mut uow, &erasure).await? {
            Outcome::Deleted => {
                uow.commit().await?;
                Ok(OperatorDeletion::Deleted(Deleted { user, sole, joined }))
            }
            // A workspace that the user came to own since the step's read, with another member, such
            // as one that they created and another user joined, or one that they joined since and
            // its owner transferred to them: the step's lock holds no membership that it didn't
            // read.
            Outcome::OwnsSharedWorkspace { workspaces } => {
                Ok(OperatorDeletion::OwnsSharedWorkspaces { workspaces })
            }
            Outcome::AccountChanged => Ok(OperatorDeletion::AccountChanged),
        },
    }
}
