//! The personal data contract of `workspaces` (ADR-0031): it exports the workspaces whose only member
//! is the user (the accounts spec's "What an export holds"), and, once `access::erasable` has
//! locked the user's memberships, and found that no workspace they own has another member, it has
//! `access` end each membership, with its signal, then deletes each workspace they own, with
//! everything in it, and in each other workspace records and publishes that they left
//! (ACCOUNTS-013, ACCOUNTS-014, the workspaces spec's "Erasure").

use platform::{
    authn::{BoxFuture, Principal},
    db::UnitOfWork,
    errors::Internal,
    personal_data::{Column, ErasureError, ExportArchive, PersonalData, pages},
    types::WorkspaceId,
};

use super::{repo, service};
use crate::modules::access::{self, AccessError, Role};

/// The contract.
pub(crate) struct Contract;

impl PersonalData for Contract {
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: &[Column] = &[
            Column::new("workspaces", "name"),
            // part: workspace_setup
            Column::new("workspace_setups", "name"),
            // end part: workspace_setup
        ];
        COLUMNS
    }

    fn export<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        export: &'a mut ExportArchive,
    ) -> BoxFuture<'a, Result<(), Internal>> {
        Box::pin(async move {
            let sole = access::sole_workspaces(uow, export.user())
                .await
                .map_err(internal)?;
            let mut document = export.document("workspaces/workspaces.json");
            for ids in pages(&sole) {
                let page = repo::exported(uow, ids).await?;
                export.write(uow, &mut document, &page).await?;
            }
            export.finish(uow, document).await?;
            // part: workspace_setup
            let mut document = export.document("workspaces/workspace_setups.json");
            for ids in pages(&sole) {
                let page = repo::setup::exported(uow, ids).await?;
                export.write(uow, &mut document, &page).await?;
            }
            export.finish(uow, document).await?;
            // end part: workspace_setup
            Ok(())
        })
    }

    fn erase<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        principal: &'a Principal,
    ) -> BoxFuture<'a, Result<(), ErasureError>> {
        Box::pin(async move {
            let held = access::held(uow, principal).await.map_err(internal)?;
            for (workspace, role) in held {
                access::end_membership(uow, principal, workspace)
                    .await
                    .map_err(internal)?;
                if role == Role::Owner {
                    // Its only member was the user.
                    service::erase(uow, workspace).await?;
                } else {
                    left(uow, principal, workspace).await?;
                }
            }
            Ok(())
        })
    }
}

/// Records and publishes that the user left `workspace` (ACCOUNTS-014).
async fn left(
    uow: &mut UnitOfWork,
    principal: &Principal,
    workspace: WorkspaceId,
) -> Result<(), Internal> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the deletion of an account records its user leaving each workspace they shared (the workspaces spec)"
    )]
    let scope = principal.leaver_scope(workspace);
    service::left(uow, scope, workspace, principal.user_id()).await
}

fn internal(error: AccessError) -> Internal {
    match error {
        AccessError::Internal(error) => error,
    }
}
