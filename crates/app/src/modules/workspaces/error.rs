//! What `workspaces` reports (ERR-01).

use platform::errors::{Category, ErrorCode, FieldError, Internal, PlatformError, RequestError};

use crate::modules::{access::AccessError, accounts::AccountsError, auth::AuthError};
// part: files
use crate::modules::files::FilesError;
// end part: files

/// A failure of `workspaces`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum WorkspacesError {
    // part: files
    /// The picture's body is empty, or no PNG, JPEG, GIF or WebP image (WORKSPACES-020).
    #[error("the picture isn't an image of a kind the API accepts")]
    PictureNotImage,
    /// The scanner found malware in the picture, or its contents pass what it scans whole
    /// (WORKSPACES-020).
    #[error("the scanner found malware in the picture")]
    PictureMalwareDetected,
    /// The scanner or the storage didn't answer (WORKSPACES-020). The documentation of a route
    /// lists it without its cause.
    #[error("the picture can't be stored now")]
    PictureUnavailable(#[source] Option<Internal>),
    // end part: files
    /// The caller tried to remove themselves (WORKSPACES-006).
    #[error("the caller can't remove themselves")]
    CannotRemoveSelf,
    /// The user isn't a member of the workspace (WORKSPACES-006, WORKSPACES-011, WORKSPACES-013,
    /// WORKSPACES-016).
    // part: superadmins
    /// A superadmin's transfer to an address that no member's account holds answers it too
    /// (WORKSPACES-033).
    // end part: superadmins
    #[error("the user isn't a member of the workspace")]
    MemberNotFound,
    /// The member that a transfer names owns the workspace already (WORKSPACES-016).
    // part: superadmins
    /// A superadmin's transfer whose address the owner's account holds answers it too
    /// (WORKSPACES-033).
    // end part: superadmins
    #[error("the member that a transfer names owns the workspace already")]
    AlreadyOwner,
    // part: superadmins
    /// The path of a superadmin's route names no workspace (WORKSPACES-030, WORKSPACES-033).
    #[error("the path names no workspace")]
    NotFound,
    // end part: superadmins
    /// `platform` refused the request, such as by authorization, its idempotency key or its
    /// input, or couldn't check it, or the update failed its precondition (PLATFORM-071).
    #[error(transparent)]
    Platform(#[from] PlatformError),
    /// Anything else (ERR-04).
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl From<RequestError> for WorkspacesError {
    fn from(error: RequestError) -> Self {
        Self::Platform(error.into())
    }
}

impl From<AccessError> for WorkspacesError {
    fn from(error: AccessError) -> Self {
        match error {
            AccessError::Internal(error) => Self::Internal(error),
        }
    }
}

impl From<AccountsError> for WorkspacesError {
    fn from(error: AccountsError) -> Self {
        match error {
            AccountsError::Internal(error) => Self::Internal(error),
            AccountsError::Platform(error) => Self::Platform(error),
            other => Self::Internal(Internal::new(other)),
        }
    }
}

impl From<AuthError> for WorkspacesError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::Request(error) => Self::Platform(error.into()),
            AuthError::Internal(error) => Self::Internal(error),
            other => Self::Internal(Internal::new(other)),
        }
    }
}

// part: files
impl From<FilesError> for WorkspacesError {
    /// A picture's upload refused as `files` refuses an upload, in this module's terms: what
    /// isn't a supported image is no image (WORKSPACES-020).
    fn from(error: FilesError) -> Self {
        match error {
            FilesError::Empty | FilesError::UnsupportedType => Self::PictureNotImage,
            FilesError::MalwareDetected => Self::PictureMalwareDetected,
            FilesError::ScannerUnavailable(cause) | FilesError::StorageUnavailable(cause) => {
                Self::PictureUnavailable(cause)
            }
            FilesError::Platform(error) => Self::Platform(error),
            FilesError::Internal(error) => Self::Internal(error),
            other => Self::Internal(Internal::new(other)),
        }
    }
}
// end part: files

impl ErrorCode for WorkspacesError {
    fn code(&self) -> &'static str {
        match self {
            // part: files
            Self::PictureNotImage => "workspaces.picture_not_image",
            Self::PictureMalwareDetected => "workspaces.picture_malware_detected",
            Self::PictureUnavailable(_) => "workspaces.picture_unavailable",
            // end part: files
            Self::CannotRemoveSelf => "workspaces.cannot_remove_self",
            Self::MemberNotFound => "workspaces.member_not_found",
            Self::AlreadyOwner => "workspaces.already_owner",
            // part: superadmins
            Self::NotFound => "workspaces.not_found",
            // end part: superadmins
            Self::Platform(error) => error.code(),
            Self::Internal(error) => error.code(),
        }
    }

    fn title(&self) -> &'static str {
        match self {
            // part: files
            Self::PictureNotImage => "Picture not an image",
            Self::PictureMalwareDetected => "Malware detected",
            Self::PictureUnavailable(_) => "Picture unavailable",
            // end part: files
            Self::CannotRemoveSelf => "Can't remove yourself",
            Self::MemberNotFound => "Member not found",
            Self::AlreadyOwner => "Already the owner",
            // part: superadmins
            Self::NotFound => "Workspace not found",
            // end part: superadmins
            Self::Platform(error) => error.title(),
            Self::Internal(error) => error.title(),
        }
    }

    fn category(&self) -> Category {
        match self {
            // part: files
            Self::PictureNotImage | Self::PictureMalwareDetected => Category::BusinessRule,
            Self::PictureUnavailable(_) => Category::Unavailable,
            // end part: files
            Self::CannotRemoveSelf | Self::AlreadyOwner => Category::BusinessRule,
            Self::MemberNotFound => Category::NotFound,
            // part: superadmins
            Self::NotFound => Category::NotFound,
            // end part: superadmins
            Self::Platform(error) => error.category(),
            Self::Internal(error) => error.category(),
        }
    }

    fn detail(&self) -> Option<String> {
        match self {
            // part: files
            Self::PictureNotImage => Some(
                "A workspace's picture is a PNG, JPEG, GIF or WebP image, of at most 1 MiB."
                    .to_owned(),
            ),
            Self::PictureMalwareDetected => {
                Some("The malware scanner refused the image, so it wasn't stored.".to_owned())
            }
            // end part: files
            Self::CannotRemoveSelf => Some(
                "To end your own membership, leave the workspace, or, as its owner, transfer it \
                 first or delete it."
                    .to_owned(),
            ),
            Self::AlreadyOwner => Some(
                "The member that the transfer names owns the workspace already: name another."
                    .to_owned(),
            ),
            Self::Platform(error) => error.detail(),
            _ => None,
        }
    }

    fn errors(&self) -> Option<Vec<FieldError>> {
        match self {
            Self::Platform(error) => error.errors(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use platform::errors::ErrorCode;

    use super::WorkspacesError;

    #[test]
    fn err_09_the_detail_of_removing_oneself_holds_for_the_owner_too() {
        // The owner and admins may remove members (WORKSPACES-006), and the owner, who holds no
        // `workspace.leave`, transfers or deletes the workspace to end their membership
        // (WORKSPACES-014).
        assert_eq!(
            WorkspacesError::CannotRemoveSelf.detail().as_deref(),
            Some(
                "To end your own membership, leave the workspace, or, as its owner, transfer it \
                 first or delete it."
            )
        );
    }
}
