//! What a superadmin does with the deployment's workspaces: listing every one, creating one,
//! transferring any, and deleting any (the workspaces spec's "A superadmin's routes").

use std::{collections::HashMap, time::Duration};

use platform::{
    authz::{AuthorizeSuperadmin, Superadmin},
    db::UnitOfWork,
    errors::{Internal, RequestError},
    idempotency::{Claimed, IdempotencyKey},
    lists::{List, Page, Search, key},
    mail::Mail,
    rate_limit::{Bucket, Checked, LimitError, RateLimits},
    types::{EmailAddress, UserId, WorkspaceId},
};

use super::{Founder, erase, found};
use crate::modules::{
    access::{self, Census, Handover},
    accounts::{self, PublicProfile},
    audit::{self as log, Access, Entry},
    auth,
    workspaces::{
        audit::{self, Acted},
        emails::TransferredEmail,
        error::WorkspacesError,
        events as published,
        model::{Current, WorkspaceName, WorkspaceOverview, WorkspaceOwner},
        repo,
    },
};

/// What an entry that a superadmin's route records says of how the caller acted: as a
/// superadmin, as a refusal of such a route says too (SUPERADMINS-004), and not as a member of
/// the workspace.
const AS_SUPERADMIN: Acted = Acted {
    access: Some(Access::Superadmin),
};

/// The bucket of each superadmin's transfers of workspaces, each of which, with email on, sends
/// the owner before an email: 10 in 24 hours, fixed (WORKSPACES-035, SEC-13).
const TRANSFERS: Bucket = Bucket {
    name: "superadmin_transfer",
    limit: 10,
    window: Duration::from_secs(86_400),
};

/// A page of every workspace of the deployment, each with its owner and how many members it
/// has, the latest created first, kept to those whose name contains `search`, for a superadmin,
/// whose proof names no workspace (WORKSPACES-029, DATA-16). A workspace that a deletion takes
/// between the reads drops out of the page.
pub(in crate::modules::workspaces) async fn every(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    search: Option<&Search>,
    page: &Page,
) -> Result<List<WorkspaceOverview>, WorkspacesError> {
    let rows = repo::superadmin::every(uow, superadmin, search, page).await?;
    let listed = page.list(rows, |(id, _, created_at)| key(*created_at, id.uuid()));
    let ids: Vec<_> = listed.items.iter().map(|(id, _, _)| *id).collect();
    let mut census: HashMap<WorkspaceId, Census> = access::census(uow, superadmin, &ids).await?;
    let owners: Vec<UserId> = census.values().map(|counted| counted.owner).collect();
    let profiles: HashMap<UserId, PublicProfile> = accounts::profiles(uow, &owners)
        .await?
        .into_iter()
        .map(|profile| (profile.id, profile))
        .collect();
    let items = listed
        .items
        .into_iter()
        .filter_map(|(id, name, created_at)| {
            let counted = census.remove(&id)?;
            let owner = profiles.get(&counted.owner)?;
            Some(WorkspaceOverview {
                id,
                name,
                created_at,
                member_count: counted.members,
                owner: WorkspaceOwner {
                    user_id: owner.id,
                    name: owner.name.clone(),
                    email: owner.email.clone(),
                },
            })
        })
        .collect();
    Ok(List {
        items,
        next_cursor: listed.next_cursor,
    })
}

/// Creates a workspace named `name` that the caller owns, for a superadmin, in the unit of work
/// that their proof opened, which claims `key` first, so a retry with the same key and request
/// answers the same workspace: the workspace, the owner's membership, the entry in the
/// workspace's log, the entry in the superadmin's own, and the event that tells the caller's
/// streams, with the session that created it, commit together (WORKSPACES-031, PLATFORM-036).
pub(in crate::modules::workspaces) async fn create(
    mut uow: UnitOfWork,
    superadmin: &Superadmin,
    key: Option<&IdempotencyKey>,
    name: WorkspaceName,
) -> Result<Current, WorkspacesError> {
    let caller = superadmin.principal();
    if let Claimed::Replay(created) = uow.claim(caller.user_id(), key).await? {
        return Ok(created);
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "a superadmin who creates a workspace is recorded as its owner (the workspaces spec)"
    )]
    let founder = Founder {
        owner: caller.user_id(),
        scope: |workspace| superadmin.owner_scope(workspace),
    };
    let created = found(&mut uow, &name, founder).await?;
    let workspace = created.workspace.id;
    // The superadmin's own log holds the creation too, since the workspace's goes with it.
    let entry = Entry::detailed(
        audit::WORKSPACE_CREATED,
        audit::WORKSPACE,
        workspace.uuid(),
        AS_SUPERADMIN,
    );
    log::record(&mut uow, caller.audit_scope(), entry).await?;
    let payload = published::MembershipCreated {
        workspace_id: workspace,
        session_id: caller.session_id(),
    };
    uow.publish_to_user(&published::MEMBERSHIP_CREATED, caller.user_id(), &payload)
        .await?;
    uow.commit_with(&created).await?;
    Ok(created)
}

/// Deletes `workspace`, the workspace that the path names, whoever its members are, with
/// everything in it, for a superadmin, in the unit of work that their proof opened, once their
/// session has proved who its user is: the entry in the superadmin's own log, the end of every
/// membership, each with its access-change signal, the workspace and the jobs enqueued for it
/// commit together. `workspace` is `None` when the path's ID isn't a UUID, which names no
/// workspace, as an ID that no workspace has names none (WORKSPACES-030, PLATFORM-072).
pub(in crate::modules::workspaces) async fn delete(
    mut uow: UnitOfWork,
    superadmin: &Superadmin,
    workspace: Option<WorkspaceId>,
) -> Result<(), WorkspacesError> {
    let caller = superadmin.principal();
    auth::require_recent_proof(&mut uow, caller).await?;
    let workspace = workspace.ok_or(WorkspacesError::NotFound)?;
    // The entry's foreign keys read the caller's row, so it is written before any row of the
    // workspace is locked (the workspaces spec's "Deleting a workspace"). It says that the
    // caller deleted the workspace as a superadmin, not as its owner.
    let entry = Entry::detailed(
        audit::WORKSPACE_DELETED,
        audit::WORKSPACE,
        workspace.uuid(),
        AS_SUPERADMIN,
    );
    log::record(&mut uow, caller.audit_scope(), entry).await?;
    if !access::dissolve_any(&mut uow, superadmin, workspace).await? {
        // No workspace has the ID: the unit of work rolls back, and the entry with it.
        return Err(WorkspacesError::NotFound);
    }
    erase(&mut uow, workspace).await?;
    Ok(uow.commit().await?)
}

/// Makes the member of `workspace`, the workspace that the path names, whose account holds the
/// address `to`, whatever their role, its owner, and the owner before an admin, whoever its
/// members are, for a superadmin, once the transfer has counted in the caller's bucket of
/// transfers, in the unit of work that `authorize` opens then, once their session has proved who
/// its user is: the two roles, the two access-change signals, the entry in the workspace's log
/// and the one in the superadmin's own, the members' event and, with email on, the email that
/// tells the owner before commit together. `workspace` is `None` when the path's ID isn't a
/// UUID, which names no workspace, as an ID that no workspace has names none (WORKSPACES-032 to
/// WORKSPACES-035, PLATFORM-072).
pub(in crate::modules::workspaces) async fn transfer(
    authorize: AuthorizeSuperadmin,
    limits: &RateLimits,
    mail: &Mail,
    workspace: Option<WorkspaceId>,
    to: &EmailAddress,
) -> Result<(), WorkspacesError> {
    // The count commits by itself, before the unit of work opens (PLATFORM-011).
    let counted = authorize.principal().user_id();
    let checked = limits
        .check(TRANSFERS, counted.uuid().as_bytes())
        .await
        .map_err(|error| match error {
            LimitError::RateLimited => WorkspacesError::from(RequestError::RateLimited),
            LimitError::Internal(error) => WorkspacesError::Internal(error),
        })?;
    let (mut uow, proof) = authorize.open().await?;
    let superadmin = &proof;
    let caller = superadmin.principal();
    auth::require_recent_proof(&mut uow, caller).await?;
    let workspace = workspace.ok_or(WorkspacesError::NotFound)?;
    // No lock: an account that a deletion takes once it is read has no membership left for the
    // transfer to find (the workspaces spec's "A superadmin's routes").
    let user = accounts::find_by_email(&mut uow, to).await?;
    let Some(Handover { from, transfer }) =
        access::transfer_any(&mut uow, superadmin, workspace, user).await?
    else {
        return Err(WorkspacesError::NotFound);
    };
    let to = match (transfer, user) {
        (access::Transfer::Transferred, Some(user)) => user,
        (access::Transfer::Owner, _) => return Err(WorkspacesError::AlreadyOwner),
        _ => return Err(WorkspacesError::MemberNotFound),
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "a superadmin who transfers a workspace is recorded in its log, of which they may \
                  be no member (the workspaces spec)"
    )]
    let scope = superadmin.transfer_scope(workspace);
    for scope in [scope, caller.audit_scope()] {
        let entry = Entry::detailed(
            audit::WORKSPACE_TRANSFERRED,
            audit::WORKSPACE,
            workspace.uuid(),
            AS_SUPERADMIN,
        )
        .targeting(Some(to));
        log::record(&mut uow, scope, entry).await?;
    }
    let payload = published::WorkspaceTransferred {
        workspace_id: workspace,
        owner_id: to,
        previous_owner_id: from,
    };
    uow.publish_to_workspace(&published::WORKSPACE_TRANSFERRED, workspace, &payload)
        .await?;
    if mail.is_on() {
        tell_owner_before(&mut uow, superadmin, (mail, &checked), workspace, from).await?;
    }
    Ok(uow.commit().await?)
}

/// Enqueues in `uow` the email that tells `from`, the owner before of `workspace`, of a
/// superadmin's transfer of it, with `checked`, the proof that the caller's bucket of transfers
/// counted it (WORKSPACES-034, SEC-13).
async fn tell_owner_before(
    uow: &mut UnitOfWork,
    superadmin: &Superadmin,
    (mail, checked): (&Mail, &Checked),
    workspace: WorkspaceId,
    from: UserId,
) -> Result<(), WorkspacesError> {
    // The transfer holds the owner before's membership, so their account is there.
    let address = accounts::address(uow, from)
        .await?
        .ok_or_else(|| Internal::new("the owner before has no account"))?;
    let (name, _, _) = repo::read(uow, workspace).await?;
    let told = TransferredEmail {
        to: address.email,
        workspace: name,
    }
    .render()?;
    mail.send(uow, superadmin.principal().job_scope(), told, checked)
        .await?;
    Ok(())
}
