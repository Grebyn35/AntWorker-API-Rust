//! What `access` does for a superadmin, whose proof names no workspace: the census of the
//! deployment's workspaces, which their list reads (WORKSPACES-029), the end of every membership
//! of the workspace that they delete, and the change of the owner of the workspace that they
//! transfer (ACCESS-011).

use std::collections::HashMap;

use platform::{
    authz::Superadmin,
    db::UnitOfWork,
    types::{UserId, WorkspaceId},
};

use super::changes::{Transfer, end_all, hand_over};
use crate::modules::access::{
    error::AccessError,
    repo::{self, superadmin::Held},
};

/// Who owns a workspace, and how many members it has, as a superadmin sees them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Census {
    /// The workspace's owner (ACCESS-001).
    pub(crate) owner: UserId,
    /// How many members the workspace has, its owner among them.
    pub(crate) members: i64,
}

/// The owner and the number of members of each of `workspaces`, which the superadmin's list
/// read, for a superadmin, whose proof names no workspace (WORKSPACES-029, DATA-16). A
/// workspace that a deletion took since is left out.
pub(crate) async fn census(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    workspaces: &[WorkspaceId],
) -> Result<HashMap<WorkspaceId, Census>, AccessError> {
    let rows = repo::superadmin::census(uow, superadmin, workspaces).await?;
    Ok(rows
        .into_iter()
        .map(|(workspace, owner, members)| (workspace, Census { owner, members }))
        .collect())
}

/// Ends every membership of `workspace`, the workspace that the path of a superadmin's deletion
/// names, each with its signal (ACCESS-006), before `workspaces` deletes it, and returns whether
/// the workspace was there. It locks the owner's membership first, whoever owns the workspace
/// once the lock is taken, as the owner's own deletion holds it from its authorization on, so it
/// takes turns with whatever else holds it: a transfer, the owner's deletion of the workspace,
/// or the deletion of the owner's account (ACCESS-011, DATA-20).
pub(crate) async fn dissolve_any(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    workspace: WorkspaceId,
) -> Result<bool, AccessError> {
    if hold_owner(uow, superadmin, workspace).await?.is_none() {
        return Ok(false);
    }
    end_all(uow, workspace).await?;
    Ok(true)
}

/// What a superadmin's transfer of a workspace came to, in a workspace that was there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Handover {
    /// The owner whose membership the transfer locked, who owned the workspace before it.
    pub(crate) from: UserId,
    /// What the transfer came to.
    pub(crate) transfer: Transfer,
}

/// Makes `to`, a member of `workspace`, the workspace that the path of a superadmin's transfer
/// names, whatever their role, its owner, and the owner before an admin, with both signals
/// (ACCESS-006), as an owner's transfer does, or answers why it changed nothing; `to` is `None`
/// when no account holds the address that the transfer names, which names no member. It returns
/// `None` when the workspace isn't there. It locks the owner's membership first, whoever owns the workspace once
/// the lock is taken, as the owner's own transfer holds it from its authorization on, so it takes
/// turns with whatever else holds it: a transfer, the owner's deletion of the workspace, or the
/// deletion of the owner's account (ACCESS-011, DATA-20).
pub(crate) async fn transfer_any(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    workspace: WorkspaceId,
    to: Option<UserId>,
) -> Result<Option<Handover>, AccessError> {
    let Some(from) = hold_owner(uow, superadmin, workspace).await? else {
        return Ok(None);
    };
    let transfer = match to {
        Some(to) => hand_over(uow, workspace, from, to).await?,
        None => Transfer::NotMember,
    };
    Ok(Some(Handover { from, transfer }))
}

/// Locks the membership of `workspace`'s owner until the unit of work ends, whoever owns it once
/// the lock is taken, and returns the owner, or `None` when the workspace has none, since it is
/// gone, or never was (ACCESS-011). A transfer that the lock waited for made the member it waited
/// at an admin, so the lock is taken again, at the new owner's.
async fn hold_owner(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    workspace: WorkspaceId,
) -> Result<Option<UserId>, AccessError> {
    loop {
        match repo::superadmin::hold_owner(uow, superadmin, workspace).await? {
            Held::Locked(owner) => return Ok(Some(owner)),
            Held::Moved => {}
            Held::Gone => return Ok(None),
        }
    }
}
