//! Roles and memberships (ACCESS-001).

use platform::{
    errors::Internal,
    types::{Invalid, Timestamp, UserId, WorkspaceId},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::permissions;

/// A member's role, from the highest rank to the lowest (ACCESS-001, SEC-09).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    /// The one member who owns the workspace.
    Owner,
    /// A member who manages the members below them.
    Admin,
    /// A member.
    Member,
}

impl Role {
    /// Every role, from the highest rank to the lowest.
    pub(crate) const ALL: [Self; 3] = [Self::Owner, Self::Admin, Self::Member];

    /// The role's name, as the database's `workspace_role` and the API write it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }

    /// The role named `name`, which a query read or `Authorized<P>` carries.
    pub(crate) fn from_name(name: &str) -> Result<Self, Internal> {
        match name {
            "owner" => Ok(Self::Owner),
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            _ => Err(Internal::new("a role that access doesn't know")),
        }
    }

    /// The role a request names in `value`, or why it isn't one.
    pub(crate) fn parse(value: &str) -> Result<Self, Invalid> {
        Self::from_name(value)
            .map_err(|_| Invalid::new("invalid", "A role is owner, admin or member."))
    }

    /// The names of the permissions the role holds, in the matrix's order, which a workspace
    /// shows the member whose role it is (ACCESS-002, WORKSPACES-007).
    pub(crate) fn permissions(self) -> Vec<&'static str> {
        permissions::held(self)
    }

    /// The role's rank: the higher, the more it may do.
    fn rank(self) -> u8 {
        match self {
            Self::Owner => 3,
            Self::Admin => 2,
            Self::Member => 1,
        }
    }

    /// Whether a member at this role may act on a member at `other` (SEC-09), which `access`
    /// alone decides (SEC-08).
    pub(in crate::modules::access) fn outranks(self, other: Self) -> bool {
        self.rank() > other.rank()
    }
}

/// One member of one workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Membership {
    /// The membership's ID, which breaks a tie between memberships that share a joining time in
    /// a list's order (API-06).
    pub(crate) id: uuid::Uuid,
    /// The workspace.
    pub(crate) workspace_id: WorkspaceId,
    /// The member.
    pub(crate) user_id: UserId,
    /// The member's role.
    pub(crate) role: Role,
    /// When the member joined.
    pub(crate) joined_at: Timestamp,
}

/// The memberships of a user whose account a deletion erases, which [`erasable`] locks
/// (ACCESS-008).
///
/// [`erasable`]: crate::modules::access::erasable
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Erasable {
    /// The workspaces the user owns that have another member, in the order of their IDs, each of
    /// which refuses the deletion (ACCOUNTS-012), and which the operator's deletion shows as it
    /// refuses (ACCOUNTS-041).
    pub(crate) shared_owned: Vec<WorkspaceId>,
    /// How many workspaces the user owns whose only member they are, which the deletion deletes.
    pub(crate) sole: usize,
    /// Of how many workspaces that another member owns the user is a member, whose memberships
    /// the deletion ends.
    pub(crate) joined: usize,
}

impl Erasable {
    /// Whether the account may be deleted: no workspace that the user owns has another member.
    pub(crate) fn allows(&self) -> bool {
        self.shared_owned.is_empty()
    }
}

/// Which of a workspace's members a page of them holds (WORKSPACES-004).
#[derive(Clone, Debug, Default)]
pub(crate) struct MemberFilter {
    /// Only the members of this role.
    pub(crate) role: Option<Role>,
    /// Only these users, when a search found them.
    pub(crate) users: Option<Vec<UserId>>,
}

/// A membership, as its user's export holds it (the accounts spec's "What an export holds").
#[derive(Debug, Serialize)]
pub(super) struct ExportedMembership {
    /// Its ID, which orders the export's pages, and which the export leaves out.
    #[serde(skip)]
    pub(super) id: uuid::Uuid,
    pub(super) workspace_id: WorkspaceId,
    pub(super) role: Role,
    pub(super) created_at: Timestamp,
    pub(super) updated_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use utoipa::PartialSchema;

    use super::*;

    #[test]
    fn access_001_a_role_is_owner_admin_or_member_and_ranks_in_that_order() {
        for role in [Role::Owner, Role::Admin, Role::Member] {
            assert_eq!(Role::from_name(role.name()).unwrap(), role);
        }
        assert!(Role::from_name("guest").is_err());
        assert!(Role::Owner.outranks(Role::Admin) && Role::Admin.outranks(Role::Member));
        assert!(!Role::Admin.outranks(Role::Admin) && !Role::Member.outranks(Role::Owner));
    }

    #[test]
    fn access_001_the_document_lists_the_roles_from_the_highest_rank_to_the_lowest() {
        let schema = serde_json::to_value(Role::schema()).unwrap();

        let listed: Vec<Role> = schema["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| Role::from_name(name.as_str().unwrap()).unwrap())
            .collect();

        assert_eq!(listed, Role::ALL);
        assert!(listed.windows(2).all(|pair| pair[0].outranks(pair[1])));
    }
}
