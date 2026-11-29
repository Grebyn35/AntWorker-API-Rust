//! Who may call a route: the access level that each builder of `Routes` gives the routes it adds
//! (API-14).

/// Who may call a route (API-14).
#[derive(Clone, Copy, Debug)]
pub(super) enum Access {
    /// Anyone, without authentication.
    Public,
    /// A caller whom a `Principal` proves, whose account has proved its email address while the
    /// deployment sends email (AUTH-025), has accepted the terms of service in force while the
    /// deployment names its terms (AUTH-106), and has a second factor while the deployment
    /// requires one (AUTH-070).
    User,
    /// A caller whom a `Principal` proves, whose account may still have to prove its email
    /// address: a route that proving it needs (AUTH-025).
    Verifying,
    /// A caller whom a `Principal` proves, as for `User`, but whose account may not have accepted
    /// the terms of service in force, or may have no second factor while the deployment requires
    /// one: a route that setting one up needs (AUTH-070, AUTH-106).
    Enrolling,
    /// A caller whom a `Principal` proves, as for `User`, but whose account may not have accepted
    /// the terms of service in force, or may have no second factor while the deployment requires
    /// one: a route that reading or accepting the terms needs (AUTH-106, AUTH-070).
    Accepting,
    /// A caller whom a `Principal` proves, as for `User`, but whose account may not have accepted
    /// the terms of service in force: a route that leaving needs, such as deleting the account
    /// (AUTH-106).
    Leaving,
    /// A member of the workspace in the path whom `Authorized<P>` proves, for the permission
    /// of this name.
    Workspace(&'static str),
    /// A member of the workspace in the path whom `Authorized<P>` proves, for the permission of
    /// this name, as for `Workspace`, but whose account may not have accepted the terms of service
    /// in force: a route that leaving needs, such as transferring the workspace (AUTH-106).
    WorkspaceLeaving(&'static str),
    // part: superadmins
    /// A superadmin of the deployment, whom `Superadmin` proves (ADR-0062).
    Superadmin,
    // end part: superadmins
}

impl Access {
    /// The value of the operation's `x-access` extension.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::User | Self::Verifying | Self::Enrolling | Self::Accepting | Self::Leaving => {
                "user"
            }
            Self::Workspace(_) | Self::WorkspaceLeaving(_) => "workspace",
            // part: superadmins
            Self::Superadmin => "superadmin",
            // end part: superadmins
        }
    }

    /// The permission of a workspace's route, or `None` for any other route.
    pub(super) fn permission(self) -> Option<&'static str> {
        match self {
            Self::Workspace(permission) | Self::WorkspaceLeaving(permission) => Some(permission),
            _ => None,
        }
    }
}
