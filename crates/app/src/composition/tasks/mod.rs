//! The subcommands that an operator runs (ARCH-14): [`Operation`], such as
//! `remove-second-factor`, each with what it takes and what it does, as a [`Done`], which
//! `main.rs` takes into its own.
// part: removal
//! An optional part's subcommand has its refusal and its function in a file of its own.
// end part: removal

// part: workspace_setup
mod setup;
// end part: workspace_setup
// part: superadmins
mod superadmin;
// end part: superadmins

use platform::{
    db::Database,
    errors::Internal,
    mail::Mail,
    types::{EmailAddress, WorkspaceId},
};

use crate::modules::{accounts, auth};

// part: workspace_setup
pub use self::setup::SetupRefused;
use self::setup::setup_workspace;
// end part: workspace_setup
// part: superadmins
use self::superadmin::superadmin;
pub use self::superadmin::{SuperadminCommand, SuperadminRefused};
// end part: superadmins

/// A subcommand that an operator runs against the accounts, on a deployment's server, with what
/// the operator gives it (ARCH-14). Each is one variant here, with its arm in [`Operation::run`],
/// and the binary takes them all into its own subcommands.
#[derive(clap::Subcommand)]
pub enum Operation {
    /// Removes the authenticator app and the recovery codes of the account that holds an
    /// address, ends every session of the account, and tells the address, for a user who lost
    /// both, once the operator has checked that the person who asks owns the account. Exits 1,
    /// changing nothing, when no account holds the address or it has no app.
    RemoveSecondFactor {
        /// The account's email address.
        email: String,
    },
    /// Ends every session of the account that holds an address, or, with `--all`, of every
    /// account. Exits 1, changing nothing, when no account holds the address, or when no session
    /// is there to end.
    EndSessions {
        /// The account's email address.
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        email: Option<String>,
        /// Ends the sessions of every account.
        #[arg(long)]
        all: bool,
    },
    /// Deletes the account that holds an address, as the account's own deletion deletes it, with
    /// each workspace whose only member is its user, once the operator has checked that the
    /// person who asks owns the address. Without `--confirm`, it changes nothing, and shows what
    /// the deletion would delete. Exits 1, changing nothing, when no account holds the address,
    /// when its user owns a workspace that has another member, showing the ID of each such
    /// workspace, or, with `--confirm`, when
    /// another transaction, such as a request of the user's or a job, held what the deletion
    /// deletes, or a request of the user's added a membership while it ran.
    DeleteAccount {
        /// The account's email address.
        email: String,
        /// Deletes the account, where the subcommand otherwise shows what it would delete.
        #[arg(long)]
        confirm: bool,
    },
    // part: workspace_setup
    /// Creates a workspace, owned by the account that holds an address, and, with email on,
    /// creates that account when no account holds the address, and tells the address. Exits 1,
    /// changing nothing, when the name, the address or the owner's name given isn't one; with
    /// email on, when the account that holds the address has a password or a sign-in provider
    /// and hasn't proved the address, when no account holds it and no owner's name was given, or
    /// when an account takes the address while the run creates one; with email off, when no
    /// account holds the address, or the account has no password and no sign-in provider; and
    /// when an earlier run was given the name.
    SetupWorkspace {
        /// The workspace's name.
        name: String,
        /// Its owner's email address.
        email: String,
        /// Its owner's name, for the account that the run creates when none holds the address.
        owner_name: Option<String>,
    },
    // end part: workspace_setup
    // part: superadmins
    /// Makes an account a superadmin of the deployment, ends its being one, or lists the
    /// deployment's superadmins.
    Superadmin {
        /// What to do.
        #[command(subcommand)]
        command: SuperadminCommand,
    },
    // end part: superadmins
}

/// What a subcommand that an operator runs did.
pub struct Done {
    /// What it did, for the subcommand's log, without personal data (OPS-03, OBS-04).
    pub outcome: String,
    /// What it shows the operator who ran it, a line each, which the binary prints to its
    /// standard output, outside the logs, since a line may hold personal data, as what
    /// `delete-account` would delete holds the account's name (ACCOUNTS-040).
    pub shown: Vec<String>,
}

impl Done {
    /// A subcommand that did `outcome`, and shows nothing.
    fn of(outcome: impl Into<String>) -> Self {
        Self {
            outcome: outcome.into(),
            shown: Vec::new(),
        }
    }
}

/// Why an operator's subcommand changed nothing, which its message says without personal data,
/// since the logs hold none (OPS-03, OBS-04), and what it shows the operator besides
/// ([`Refused::shown`]).
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    /// Why `remove-second-factor` changed nothing.
    #[error(transparent)]
    RemoveSecondFactor(#[from] RemovalRefused),
    /// Why `end-sessions` changed nothing.
    #[error(transparent)]
    EndSessions(#[from] EndingRefused),
    /// Why `delete-account` changed nothing.
    #[error(transparent)]
    DeleteAccount(#[from] DeletionRefused),
    // part: workspace_setup
    /// Why `setup-workspace` changed nothing.
    #[error(transparent)]
    SetupWorkspace(#[from] SetupRefused),
    // end part: workspace_setup
    // part: superadmins
    /// Why `superadmin` changed nothing.
    #[error(transparent)]
    Superadmin(#[from] SuperadminRefused),
    // end part: superadmins
}

impl Refused {
    /// What the refusal shows the operator who ran the subcommand, a line each, which the binary
    /// prints to its standard output, outside the logs, as it prints those of a [`Done`]: the IDs
    /// of the workspaces that keep `delete-account` from deleting, a list that has no bound
    /// (ACCOUNTS-041, OPS-03). Any other refusal shows nothing.
    pub fn shown(&self) -> Vec<String> {
        match self {
            Self::DeleteAccount(refused) => refused.shown(),
            _ => Vec::new(),
        }
    }
}

impl Operation {
    /// Runs the subcommand on `database`, telling whom it tells through `mail` while email is
    /// on, and answers what it did, or why it changed nothing.
    pub async fn run(self, database: &Database, mail: &Mail) -> Result<Done, Refused> {
        match self {
            Self::RemoveSecondFactor { email } => {
                let done = remove_second_factor(database, mail, &email).await?;
                Ok(Done::of(done))
            }
            Self::EndSessions { email, .. } => {
                let done = end_sessions(database, email.as_deref()).await?;
                Ok(Done::of(done))
            }
            Self::DeleteAccount { email, confirm } => {
                let deletion = accounts::Deletion::new(super::contracts(mail));
                Ok(delete_account(database, mail, &deletion, &email, confirm).await?)
            }
            // part: superadmins
            Self::Superadmin { command } => superadmin(database, mail, command)
                .await
                .map_err(Refused::from),
            // end part: superadmins
            // part: workspace_setup
            Self::SetupWorkspace {
                name,
                email,
                owner_name,
            } => setup_workspace(database, mail, &name, &email, owner_name.as_deref())
                .await
                .map(Done::of)
                .map_err(Refused::from),
            // end part: workspace_setup
        }
    }
}

/// Why the subcommand `remove-second-factor` changed nothing, which its message says without the
/// address, since the logs hold no personal data (AUTH-072, OBS-04).
#[derive(Debug, thiserror::Error)]
pub enum RemovalRefused {
    /// What the operator gave isn't an email address.
    #[error("the address given isn't an email address, so no account holds it: nothing changed")]
    NotAnAddress,
    /// No account holds the address.
    #[error("no account holds the address: nothing changed")]
    NoAccount,
    /// The account that holds the address has no authenticator app.
    #[error("the account that holds the address has no authenticator app: nothing changed")]
    NoApp,
    /// The removal couldn't run.
    #[error(transparent)]
    Internal(#[from] Internal),
}

/// Removes the authenticator app and the recovery codes of the account that holds `email`, on
/// `database`, ends every session of its user, and tells the address through `mail` while email
/// is on, for the subcommand `remove-second-factor`, which the operator runs once they have
/// checked that the person who asks owns the account, and answers what it did, for the
/// subcommand's log (AUTH-072, ADR-0135).
async fn remove_second_factor(
    database: &Database,
    mail: &Mail,
    email: &str,
) -> Result<&'static str, RemovalRefused> {
    let Ok(email) = platform::types::EmailAddress::parse(email) else {
        return Err(RemovalRefused::NotAnAddress);
    };
    match auth::remove_second_factor(database, mail, &email).await? {
        auth::Removal::Removed if mail.is_on() => Ok(
            "removed the account's authenticator app and recovery codes, and ended every \
             session of it; the account signs in without a second factor, and its address is told",
        ),
        auth::Removal::Removed => Ok(
            "removed the account's authenticator app and recovery codes, and ended every \
             session of it; the account signs in without a second factor, and email is off, so \
             its address isn't told",
        ),
        auth::Removal::NoAccount => Err(RemovalRefused::NoAccount),
        auth::Removal::NoApp => Err(RemovalRefused::NoApp),
    }
}

/// Why the subcommand `end-sessions` changed nothing, which its message says without the address,
/// since the logs hold no personal data (AUTH-094, OBS-04).
#[derive(Debug, thiserror::Error)]
pub enum EndingRefused {
    /// What the operator gave isn't an email address.
    #[error("the address given isn't an email address, so no account holds it: nothing changed")]
    NotAnAddress,
    /// No account holds the address.
    #[error("no account holds the address: nothing changed")]
    NoAccount,
    /// The account that holds the address has no session.
    #[error("the account that holds the address has no session: nothing changed")]
    NoSession,
    /// No account has a session.
    #[error("no account has a session: nothing changed")]
    NoSessions,
    /// The end couldn't run.
    #[error(transparent)]
    Internal(#[from] Internal),
}

/// Ends, on `database`, every session of the account that holds `email`, or of every account
/// when it is `None`, as the subcommand's `--all` asks, for the subcommand `end-sessions`, and
/// answers what it did, with how many sessions it ended, and for every account's, of how many
/// accounts, for the subcommand's log (AUTH-094).
async fn end_sessions(database: &Database, email: Option<&str>) -> Result<String, EndingRefused> {
    let Some(email) = email else {
        return match auth::end_every_session(database).await? {
            auth::Ending::Ended { sessions, users } => Ok(format!(
                "ended every session of every account: sessions {sessions}, accounts {users}"
            )),
            auth::Ending::NoAccount | auth::Ending::NoSession => Err(EndingRefused::NoSessions),
        };
    };
    let Ok(email) = platform::types::EmailAddress::parse(email) else {
        return Err(EndingRefused::NotAnAddress);
    };
    match auth::end_sessions_of(database, &email).await? {
        auth::Ending::Ended { sessions, .. } => Ok(format!(
            "ended every session of the account that holds the address: sessions {sessions}"
        )),
        auth::Ending::NoAccount => Err(EndingRefused::NoAccount),
        auth::Ending::NoSession => Err(EndingRefused::NoSession),
    }
}

/// Why the subcommand `delete-account` changed nothing, which its message says without the
/// address, since the logs hold no personal data (ACCOUNTS-041, OBS-04).
#[derive(Debug, thiserror::Error)]
pub enum DeletionRefused {
    /// What the operator gave isn't an email address.
    #[error("the address given isn't an email address, so no account holds it: nothing changed")]
    NotAnAddress,
    /// No account holds the address.
    #[error("no account holds the address: nothing changed")]
    NoAccount,
    /// The account's user owns `workspaces`, which have another member (ACCOUNTS-012), whose
    /// number the message says, and whose IDs [`DeletionRefused::shown`] shows (ACCOUNTS-041).
    #[error(
        "the account's user owns workspaces that have another member, {} of them, and the \
         account is deleted only once each has another owner, or no other member: nothing \
         changed",
        .workspaces.len()
    )]
    OwnsSharedWorkspaces {
        /// Which, in the order of their IDs.
        workspaces: Vec<WorkspaceId>,
    },
    /// Another transaction, such as a request of the user's or a job, held what the deletion
    /// deletes, or a request of the user's added a membership while it ran (ACCOUNTS-016).
    #[error(
        "another transaction, such as a request of the account's user or a job, held what the \
         deletion deletes, or a request of the user's added a membership while it ran: nothing \
         changed; run it again"
    )]
    AccountChanged,
    /// The deletion couldn't run.
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl DeletionRefused {
    /// What the refusal shows the operator, a line each: for workspaces that the account's user
    /// owns with another member, the ID of each, in the order of the IDs, on a line that follows
    /// one that says what they are; nothing for any other refusal (ACCOUNTS-041).
    pub fn shown(&self) -> Vec<String> {
        match self {
            Self::OwnsSharedWorkspaces { workspaces } => std::iter::once(
                "The workspaces that the account's user owns with another member:".to_owned(),
            )
            .chain(
                workspaces
                    .iter()
                    .map(|workspace| format!("  workspace {workspace}")),
            )
            .collect(),
            Self::NotAnAddress | Self::NoAccount | Self::AccountChanged | Self::Internal(_) => {
                Vec::new()
            }
        }
    }
}

/// Deletes, on `database`, through `deletion`, the account that holds `email`, as its user's own
/// deletion deletes it, when `confirm`, which tells the address through `mail` while email is on,
/// and otherwise shows what the deletion would delete, changing nothing, for the subcommand
/// `delete-account`, which the operator runs once they have checked that the person who asks
/// owns the address, and answers what it did, for the subcommand's log, with the user's ID and
/// no name or address, and what it shows the operator (ACCOUNTS-039 to ACCOUNTS-041, ADR-0271).
async fn delete_account(
    database: &Database,
    mail: &Mail,
    deletion: &accounts::Deletion,
    email: &str,
    confirm: bool,
) -> Result<Done, DeletionRefused> {
    let Ok(email) = EmailAddress::parse(email) else {
        return Err(DeletionRefused::NotAnAddress);
    };
    let step = if confirm {
        accounts::DeletionStep::Delete
    } else {
        accounts::DeletionStep::Show
    };
    match accounts::delete_for_operator(database, deletion, &email, step).await? {
        accounts::OperatorDeletion::Shown(shown) => Ok(Done {
            outcome: format!(
                "showed what deleting the account of the user {} would delete: workspaces whose \
                 only member is the user {}, workspaces of another owner that the user leaves {}; \
                 nothing changed",
                shown.user, shown.sole, shown.joined
            ),
            shown: vec![
                "The account that holds the address:".to_owned(),
                format!("  user {}", shown.user),
                format!("  name {}", shown.name.as_str()),
                format!("  created {}", shown.created_at),
                format!(
                    "Deleting it deletes the workspaces whose only member is its user, {}, and \
                     the user leaves the workspaces that another member owns, {}.",
                    shown.sole, shown.joined
                ),
                "Nothing changed: run it again with --confirm to delete the account.".to_owned(),
            ],
        }),
        accounts::OperatorDeletion::Deleted(deleted) => {
            let told = if mail.is_on() {
                "its address is told"
            } else {
                "email is off, so its address isn't told"
            };
            Ok(Done::of(format!(
                "deleted the account of the user {}: workspaces whose only member was the user {}, \
                 workspaces of another owner that the user left {}; {told}",
                deleted.user, deleted.sole, deleted.joined
            )))
        }
        accounts::OperatorDeletion::NoAccount => Err(DeletionRefused::NoAccount),
        accounts::OperatorDeletion::OwnsSharedWorkspaces { workspaces } => {
            Err(DeletionRefused::OwnsSharedWorkspaces { workspaces })
        }
        accounts::OperatorDeletion::AccountChanged => Err(DeletionRefused::AccountChanged),
    }
}
