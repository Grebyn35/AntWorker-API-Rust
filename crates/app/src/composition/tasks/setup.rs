//! The subcommand `setup-workspace`, which an operator runs to set a workspace up for its owner
//! (WORKSPACES-023 to WORKSPACES-028, ADR-0065): why it changed nothing, and what it did.

use platform::{db::Database, errors::Internal, mail::Mail};

use crate::modules::workspaces;

/// Why the subcommand `setup-workspace` changed nothing, which its message says without the
/// workspace's name or the address, since the logs hold no personal data (WORKSPACES-028,
/// OBS-04).
#[derive(Debug, thiserror::Error)]
pub enum SetupRefused {
    /// What the operator gave as the workspace's name is none.
    #[error("the name given isn't a workspace's name, of 1 to 255 characters: nothing changed")]
    NotAName,
    /// What the operator gave as the owner's address isn't an email address.
    #[error("the address given isn't an email address: nothing changed")]
    NotAnAddress,
    /// What the operator gave as the owner's name is none.
    #[error("the owner's name given isn't a name, of 1 to 100 characters: nothing changed")]
    NotAnOwnerName,
    /// An earlier run was given the name.
    #[error("an earlier run was given the name, and set its workspace up: nothing changed")]
    NameUsed,
    /// The account that holds the address has an identity, and hasn't proved the address.
    #[error(
        "the account that holds the address hasn't proved it, so it may not be its owner's: \
         nothing changed; run it again once the account has proved the address"
    )]
    AddressUnproved,
    /// No account holds the address, and the run was given no name for the one it would create.
    #[error(
        "no account holds the address, and the account to create needs its owner's name, which \
         wasn't given: nothing changed"
    )]
    OwnerNameMissing,
    /// An account took the address while the run created its own.
    #[error("an account took the address while the subcommand ran: nothing changed; run it again")]
    AddressTaken,
    /// Email is off, and no account holds the address.
    #[error(
        "no account holds the address, and with email off the subcommand creates none, since \
         its owner could set no password: nothing changed; run it again once the owner has \
         registered"
    )]
    NoAccount,
    /// Email is off, and the account that holds the address has no identity.
    #[error(
        "the account that holds the address has no password and no sign-in provider, and with \
         email off its owner can set no password: nothing changed"
    )]
    NoIdentity,
    /// The setup couldn't run.
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl From<workspaces::SetupRefusal> for SetupRefused {
    fn from(refusal: workspaces::SetupRefusal) -> Self {
        match refusal {
            workspaces::SetupRefusal::NotAName => Self::NotAName,
            workspaces::SetupRefusal::NotAnAddress => Self::NotAnAddress,
            workspaces::SetupRefusal::NotAnOwnerName => Self::NotAnOwnerName,
            workspaces::SetupRefusal::NameUsed => Self::NameUsed,
            workspaces::SetupRefusal::AddressUnproved => Self::AddressUnproved,
            workspaces::SetupRefusal::OwnerNameMissing => Self::OwnerNameMissing,
            workspaces::SetupRefusal::AddressTaken => Self::AddressTaken,
            workspaces::SetupRefusal::NoAccount => Self::NoAccount,
            workspaces::SetupRefusal::NoIdentity => Self::NoIdentity,
        }
    }
}

/// Creates the workspace named `name` on `database`, owned by the account that holds `email`,
/// which it creates, named `owner_name`, when, with email on, no account holds the address, and
/// tells the address through `mail` while email is on, for the subcommand `setup-workspace`,
/// which an operator runs, and answers what it did, with the workspace's ID, for the
/// subcommand's log (WORKSPACES-023 to WORKSPACES-028, ADR-0065).
pub(super) async fn setup_workspace(
    database: &Database,
    mail: &Mail,
    name: &str,
    email: &str,
    owner_name: Option<&str>,
) -> Result<String, SetupRefused> {
    let setup = workspaces::Setup::new(name, email, owner_name)?;
    let done: workspaces::SetupDone = workspaces::set_up(database, mail, setup).await??;
    let workspace = done.workspace;
    Ok(match (done.owner, mail.is_on()) {
        (workspaces::SetupOwner::Created, _) => format!(
            "set up the workspace {workspace}, and created its owner's account, which has no \
             password; its address is told how to set one"
        ),
        (workspaces::SetupOwner::WithoutIdentity, _) => format!(
            "set up the workspace {workspace}, whose owner is the account that holds the \
             address, which has no password yet; its address is told how to set one"
        ),
        (workspaces::SetupOwner::SignsIn, true) => format!(
            "set up the workspace {workspace}, whose owner is the account that holds the \
             address, which is told"
        ),
        (workspaces::SetupOwner::SignsIn, false) => format!(
            "set up the workspace {workspace}, whose owner is the account that holds the \
             address; email is off, so its address isn't told"
        ),
    })
}
