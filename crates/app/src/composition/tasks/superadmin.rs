//! The subcommand `superadmin`, which an operator runs to make an account a superadmin of the
//! deployment, end its being one, or list the deployment's superadmins (SUPERADMINS-001 to
//! SUPERADMINS-003, SUPERADMINS-008, ADR-0062): what it does, why it changed nothing, and what it
//! did.

use platform::{db::Database, errors::Internal, mail::Mail};

use super::Done;
use crate::modules::superadmins;

/// What the subcommand `superadmin` does.
#[derive(clap::Subcommand)]
pub enum SuperadminCommand {
    /// Makes the account that holds an address a superadmin. Exits 1, changing nothing, when no
    /// account holds the address, when, with email on, the account hasn't proved it, or when
    /// the account is one already.
    Add {
        /// The account's email address.
        email: String,
    },
    /// Ends the being a superadmin of the account that holds an address. Exits 1, changing
    /// nothing, when no account holds the address, or the account is none.
    Remove {
        /// The account's email address.
        email: String,
    },
    /// Shows the deployment's superadmins, each with the address of their account, the one made
    /// first first.
    List,
}

/// Why the subcommand `superadmin` changed nothing, which its message says without the address,
/// since the logs hold no personal data (SUPERADMINS-002, SUPERADMINS-003, OBS-04).
#[derive(Debug, thiserror::Error)]
pub enum SuperadminRefused {
    /// What the operator gave isn't an email address.
    #[error("the address given isn't an email address, so no account holds it: nothing changed")]
    NotAnAddress,
    /// No account holds the address.
    #[error("no account holds the address: nothing changed")]
    NoAccount,
    /// Email is on, and the account that holds the address hasn't proved it.
    #[error(
        "the account that holds the address hasn't proved it, so the address may not be the \
         account's user's: nothing changed; run it again once the account has proved the address"
    )]
    AddressUnproved,
    /// The account is a superadmin already.
    #[error("the account that holds the address is a superadmin already: nothing changed")]
    AlreadySuperadmin,
    /// The account is no superadmin.
    #[error("the account that holds the address is no superadmin: nothing changed")]
    NotSuperadmin,
    /// The change couldn't run.
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl From<superadmins::Refusal> for SuperadminRefused {
    fn from(refusal: superadmins::Refusal) -> Self {
        match refusal {
            superadmins::Refusal::NoAccount => Self::NoAccount,
            superadmins::Refusal::AddressUnproved => Self::AddressUnproved,
            superadmins::Refusal::AlreadySuperadmin => Self::AlreadySuperadmin,
            superadmins::Refusal::NotSuperadmin => Self::NotSuperadmin,
        }
    }
}

/// Does what `command` says on `database`, for the subcommand `superadmin`, which an operator
/// runs, and answers what it did: makes the account that holds an address a superadmin, or ends
/// its being one, or lists the deployment's superadmins. While `mail` is on, only an account
/// that has proved the address becomes one (SUPERADMINS-001 to SUPERADMINS-003,
/// SUPERADMINS-008, ADR-0062).
pub(super) async fn superadmin(
    database: &Database,
    mail: &Mail,
    command: SuperadminCommand,
) -> Result<Done, SuperadminRefused> {
    let (change, email, done) = match command {
        SuperadminCommand::Add { email } => (
            superadmins::Change::Add,
            email,
            "made the account that holds the address a superadmin; a superadmin's routes serve \
             it once it has an authenticator app",
        ),
        SuperadminCommand::Remove { email } => (
            superadmins::Change::Remove,
            email,
            "the account that holds the address is no superadmin any more",
        ),
        SuperadminCommand::List => return Ok(listed(superadmins::listed(database).await?)),
    };
    let Ok(email) = platform::types::EmailAddress::parse(&email) else {
        return Err(SuperadminRefused::NotAnAddress);
    };
    superadmins::change(database, mail.is_on(), change, &email).await??;
    Ok(Done::of(done))
}

/// What the subcommand's list did, for its log, which holds how many superadmins it listed and
/// no address, and the lines that it shows the operator: each of `superadmins` with the address
/// of their account, their ID and when they became one, or that the deployment has none
/// (SUPERADMINS-008).
fn listed(superadmins: Vec<superadmins::Listed>) -> Done {
    let outcome = format!("listed the deployment's superadmins: {}", superadmins.len());
    let shown = if superadmins.is_empty() {
        vec!["The deployment has no superadmin.".to_owned()]
    } else {
        let title = "The deployment's superadmins, with the ID of each one's user:".to_owned();
        let lines = superadmins.into_iter().map(|superadmin| {
            format!(
                "  {}  {}  since {}",
                superadmin.email.as_str(),
                superadmin.user,
                superadmin.since
            )
        });
        std::iter::once(title).chain(lines).collect()
    };
    Done { outcome, shown }
}
