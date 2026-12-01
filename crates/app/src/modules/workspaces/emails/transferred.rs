//! The email that tells the owner before of a superadmin's transfer of their workspace that
//! another of its members owns it (WORKSPACES-034), rendered from its templates in
//! `templates/workspaces/` (the platform spec's Sending email).

use askama::Template;
use platform::{errors::Internal, mail::Email, types::EmailAddress};

use crate::modules::{PRODUCT, workspaces::model::WorkspaceName};

/// The values of the email that tells the owner before of a superadmin's transfer of their
/// workspace (WORKSPACES-034).
pub(in crate::modules::workspaces) struct TransferredEmail {
    /// The address of the account of the owner before.
    pub(in crate::modules::workspaces) to: EmailAddress,
    /// The workspace's name.
    pub(in crate::modules::workspaces) workspace: WorkspaceName,
}

impl TransferredEmail {
    /// The email, rendered from its templates: which workspace another of its members owns now,
    /// by a superadmin's transfer, and that its owner before is an admin of it. It holds no
    /// secret and no link.
    pub(in crate::modules::workspaces) fn render(self) -> Result<Email, Internal> {
        let workspace = self.workspace.as_str();
        let subject = format!("You no longer own the workspace {workspace} on {PRODUCT}");
        let what = format!(
            "A superadmin of {PRODUCT} made another member of the workspace {workspace} its \
             owner, and you are one of its admins now."
        );
        let next = format!(
            "If you didn't expect this, ask the people who run {PRODUCT} about it. The \
             workspace's log, which you read as an admin, records the change."
        );
        let values = Values {
            subject: &subject,
            what: &what,
            next: &next,
        };
        let text = Text { email: &values }.render().map_err(Internal::new)?;
        let html = Html { email: &values }.render().map_err(Internal::new)?;
        Ok(Email {
            to: self.to,
            subject,
            text,
            html,
        })
    }
}

/// The values of the email's templates.
struct Values<'a> {
    subject: &'a str,
    what: &'a str,
    next: &'a str,
}

/// The email's plain-text part, whose values aren't escaped.
#[derive(Template)]
#[template(path = "workspaces/transferred.txt")]
struct Text<'a> {
    email: &'a Values<'a>,
}

/// The email's HTML part, whose values are escaped.
#[derive(Template)]
#[template(path = "workspaces/transferred.html")]
struct Html<'a> {
    email: &'a Values<'a>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspaces_034_the_email_names_the_workspace_and_what_the_transfer_did_with_no_link() {
        let email = TransferredEmail {
            to: EmailAddress::parse("ada@example.com").unwrap(),
            workspace: WorkspaceName::parse("Acme <Labs>").unwrap(),
        }
        .render()
        .unwrap();

        assert_eq!(email.to.as_str(), "ada@example.com");
        assert_eq!(
            email.subject,
            "You no longer own the workspace Acme <Labs> on AntWorker"
        );
        assert!(email.text.contains("the workspace Acme <Labs> its owner"));
        // The HTML part escapes the name.
        assert!(
            email.html.contains("Acme &lt;Labs&gt;") || email.html.contains("Acme &#60;Labs&#62;"),
            "{}",
            email.html
        );
        for part in [&email.text, &email.html] {
            assert!(
                part.contains("A superadmin of AntWorker made another member"),
                "{part}"
            );
            assert!(part.contains("you are one of its admins now"), "{part}");
            assert!(!part.contains("http"), "{part}");
        }
    }
}
