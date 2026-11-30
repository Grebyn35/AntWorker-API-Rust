//! What `auth` reports (ERR-01).

use platform::{
    errors::{Category, ErrorCode, FieldError, Internal, PlatformError, RequestError},
    rate_limit::LimitError,
};

use crate::modules::accounts::AccountsError;

/// A failure of `auth`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AuthError {
    /// Another user has the email (AUTH-002).
    #[error("another user has the email")]
    EmailInUse,
    /// The version of the terms of service that a request accepts, as a registration does, or its
    /// naming none, isn't what the deployment has in force (AUTH-107).
    // part: workspace_setup
    /// A reset that gives an account with no identity its first way in accepts them so too
    /// (AUTH-109).
    // end part: workspace_setup
    #[error("the request doesn't name the terms of service in force")]
    TermsVersionNotCurrent,
    /// The email and password match no account (AUTH-005).
    #[error("the credentials match no account")]
    InvalidCredentials,
    /// The refresh token or its session has expired (AUTH-011).
    #[error("the session has expired")]
    SessionExpired,
    /// No session has the refresh token as its current one (AUTH-012).
    #[error("the refresh token is invalid")]
    InvalidRefreshToken,
    /// The signed-in user's password is wrong, or they have none (AUTH-021).
    #[error("the password is wrong")]
    WrongPassword,
    /// The user owns a workspace that has another member, so their account isn't deleted
    /// (ACCOUNTS-012).
    #[error("the user owns a workspace that has another member")]
    OwnsSharedWorkspace,
    /// A request of the user's changed their account while its deletion ran, which rolled back
    /// (ACCOUNTS-016).
    #[error("the account changed while it was being deleted")]
    AccountChanged,
    /// The account proved its email address already (AUTH-028, AUTH-032).
    #[error("the email address is verified already")]
    EmailAlreadyVerified,
    /// The code isn't the account's (AUTH-032).
    #[error("the code is wrong")]
    WrongCode,
    /// The account has no code that lasts: its code expired, or none was issued since its last
    /// proved one (AUTH-032).
    #[error("the account has no code that lasts")]
    CodeExpired,
    /// The reset code isn't the reset code of an account that holds the address, or has expired
    /// (AUTH-038).
    #[error("the reset code resets no account's password")]
    InvalidResetCode,
    /// None of the caller's sessions has the ID (AUTH-044).
    #[error("no session of the caller's has the ID")]
    SessionNotFound,
    /// The caller has no setup of an authenticator app that lasts (AUTH-056).
    #[error("no setup of an authenticator app lasts")]
    SetupExpired,
    /// The caller has no authenticator app (AUTH-063).
    #[error("the account has no authenticator app")]
    NoSecondFactor,
    /// No sign-in waits for its second factor with the challenge (AUTH-060).
    #[error("the challenge completes no sign-in")]
    InvalidChallenge,
    /// The app's code or the recovery code that completes a sign-in, or that a reset's
    /// confirmation carries, isn't its user's (AUTH-060, AUTH-098).
    #[error("the second factor's code is wrong")]
    InvalidSecondFactor,
    /// The signed-in user's account has an authenticator app, whose code the request lacks
    /// (AUTH-065).
    #[error("the request lacks the second factor's code")]
    SecondFactorRequired,
    /// The account whose password a reset sets has an authenticator app, whose code the
    /// confirmation lacks (AUTH-098).
    #[error("the confirmation lacks the second factor's code")]
    SecondFactorMissing,
    /// The deployment requires a second factor, so the caller's app can't be removed, only
    /// replaced (AUTH-071).
    #[error("the deployment requires a second factor")]
    SecondFactorMandatory,
    /// The signed-in user's second factor's code is wrong (AUTH-065).
    #[error("the second factor's code is wrong")]
    WrongSecondFactor,
    /// The request's `provider` names no provider of the API (AUTH-100).
    #[error("no provider of the API has the key")]
    ProviderNotFound,
    /// The provider refused the exchange of the code (AUTH-077).
    #[error("the provider refused the code")]
    ProviderCodeRejected,
    /// The provider refused the API's own client, failed, answered what the API can't read, or
    /// didn't answer in time (AUTH-077).
    #[error("the provider is unavailable")]
    ProviderUnavailable(#[source] Internal),
    /// The provider gave no address, or one that ACCOUNTS-002 refuses, for a subject that no
    /// account is linked to (AUTH-076).
    #[error("the provider gave no address that an account can hold")]
    ProviderAddressMissing,
    /// The provider refused the code of a signed-in caller, whose session still authenticates
    /// them: a re-authentication's, or a link's (AUTH-080, AUTH-087).
    #[error("the provider refused the signed-in caller's code")]
    ProviderProofRejected,
    /// The subject of the provider's sign-in isn't the caller's (AUTH-101).
    #[error("the provider's account isn't the caller's")]
    WrongIdentity,
    /// The account has a password, so none is added: it changes with the current one (AUTH-086).
    #[error("the account has a password already")]
    PasswordAlreadySet,
    /// The caller has a provider identity of the provider already (AUTH-087).
    #[error("the account has an identity at the provider already")]
    ProviderAlreadyLinked,
    /// Another account's provider identity holds the subject (AUTH-087).
    #[error("the provider's account signs in to another account")]
    IdentityInUse,
    /// None of the caller's identities has the ID (AUTH-088).
    #[error("no identity of the caller's has the ID")]
    IdentityNotFound,
    /// The identity is the only way the account signs in, so it stays (AUTH-088).
    #[error("the identity is the account's last")]
    LastIdentity,
    /// A rate limit refused the request, or couldn't count it (AUTH-006).
    #[error(transparent)]
    Limit(#[from] LimitError),
    /// The request failed before `auth` ran, such as its body's validation.
    #[error(transparent)]
    Request(#[from] RequestError),
    /// Anything else (ERR-04).
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl From<AccountsError> for AuthError {
    fn from(error: AccountsError) -> Self {
        match error {
            AccountsError::Internal(error)
            | AccountsError::Platform(PlatformError::Internal(error)) => Self::Internal(error),
            AccountsError::Platform(PlatformError::Request(error)) => Self::Request(error),
            AccountsError::Limit(error) => Self::Limit(error),
            other => Self::Internal(Internal::new(other)),
        }
    }
}

impl AuthError {
    /// The detail of a refusal to change the caller's identities, if this is one (AUTH-086 to
    /// AUTH-088).
    fn identity_detail(&self) -> Option<&'static str> {
        match self {
            Self::PasswordAlreadySet => {
                Some("The account has a password: change it with the current one.")
            }
            Self::ProviderAlreadyLinked => Some(
                "An account at this provider signs in to the account already: remove it to link \
                 another.",
            ),
            Self::IdentityInUse => Some("The provider's account signs in to another account."),
            Self::LastIdentity => Some(
                "It is the only way the account signs in: add a password, or link a provider, \
                 before removing it.",
            ),
            _ => None,
        }
    }
}

impl ErrorCode for AuthError {
    fn code(&self) -> &'static str {
        match self {
            Self::EmailInUse => "auth.email_in_use",
            Self::TermsVersionNotCurrent => "auth.terms_version_not_current",
            Self::InvalidCredentials => "auth.invalid_credentials",
            Self::SessionExpired => "auth.session_expired",
            Self::InvalidRefreshToken => "auth.invalid_refresh_token",
            Self::WrongPassword => "auth.wrong_password",
            Self::OwnsSharedWorkspace => "auth.owns_shared_workspace",
            Self::AccountChanged => "auth.account_changed",
            Self::EmailAlreadyVerified => "auth.email_already_verified",
            Self::WrongCode => "auth.wrong_code",
            Self::CodeExpired => "auth.code_expired",
            Self::InvalidResetCode => "auth.invalid_reset_code",
            Self::SessionNotFound => "auth.session_not_found",
            Self::SetupExpired => "auth.setup_expired",
            Self::NoSecondFactor => "auth.no_second_factor",
            Self::InvalidChallenge => "auth.invalid_challenge",
            Self::InvalidSecondFactor => "auth.invalid_second_factor",
            Self::SecondFactorRequired => "auth.second_factor_required",
            Self::SecondFactorMissing => "auth.second_factor_missing",
            Self::SecondFactorMandatory => "auth.second_factor_mandatory",
            Self::WrongSecondFactor => "auth.wrong_second_factor",
            Self::ProviderNotFound => "auth.provider_not_found",
            Self::ProviderCodeRejected => "auth.provider_code_rejected",
            Self::ProviderUnavailable(_) => "auth.provider_unavailable",
            Self::ProviderAddressMissing => "auth.provider_address_missing",
            Self::ProviderProofRejected => "auth.provider_proof_rejected",
            Self::WrongIdentity => "auth.wrong_identity",
            Self::PasswordAlreadySet => "auth.password_already_set",
            Self::ProviderAlreadyLinked => "auth.provider_already_linked",
            Self::IdentityInUse => "auth.identity_in_use",
            Self::IdentityNotFound => "auth.identity_not_found",
            Self::LastIdentity => "auth.last_identity",
            Self::Limit(error) => error.code(),
            Self::Request(error) => error.code(),
            Self::Internal(error) => error.code(),
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::EmailInUse => "Email in use",
            Self::TermsVersionNotCurrent => "Terms version not current",
            Self::InvalidCredentials => "Invalid email or password",
            Self::SessionExpired => "Session expired",
            Self::InvalidRefreshToken => "Invalid refresh token",
            Self::WrongPassword => "Wrong password",
            Self::OwnsSharedWorkspace => "Owner of a shared workspace",
            Self::AccountChanged => "Account changed",
            Self::EmailAlreadyVerified => "Email address already verified",
            Self::WrongCode => "Wrong code",
            Self::CodeExpired => "Code expired",
            Self::InvalidResetCode => "Invalid email or reset code",
            Self::SessionNotFound => "Session not found",
            Self::SetupExpired => "Setup expired",
            Self::NoSecondFactor => "No second factor",
            Self::InvalidChallenge => "Invalid challenge",
            Self::InvalidSecondFactor => "Invalid second factor",
            Self::SecondFactorRequired => "Second factor required",
            Self::SecondFactorMissing => "Second factor missing",
            Self::SecondFactorMandatory => "Second factor mandatory",
            Self::WrongSecondFactor => "Wrong second factor",
            Self::ProviderNotFound => "Provider not found",
            Self::ProviderCodeRejected => "Provider's code rejected",
            Self::ProviderUnavailable(_) => "Provider unavailable",
            Self::ProviderAddressMissing => "Provider's address missing",
            Self::ProviderProofRejected => "Provider's proof rejected",
            Self::WrongIdentity => "Wrong identity",
            Self::PasswordAlreadySet => "Password already set",
            Self::ProviderAlreadyLinked => "Provider already linked",
            Self::IdentityInUse => "Identity in use",
            Self::IdentityNotFound => "Identity not found",
            Self::LastIdentity => "Last identity",
            Self::Limit(error) => error.title(),
            Self::Request(error) => error.title(),
            Self::Internal(error) => error.title(),
        }
    }

    fn category(&self) -> Category {
        match self {
            Self::EmailInUse | Self::TermsVersionNotCurrent => Category::Conflict,
            Self::InvalidCredentials
            | Self::SessionExpired
            | Self::InvalidRefreshToken
            | Self::InvalidResetCode
            | Self::InvalidChallenge
            | Self::InvalidSecondFactor
            | Self::SecondFactorMissing
            | Self::ProviderCodeRejected => Category::Unauthenticated,
            Self::WrongPassword
            | Self::SecondFactorRequired
            | Self::WrongSecondFactor
            | Self::WrongIdentity
            | Self::ProviderProofRejected => Category::Forbidden,
            Self::OwnsSharedWorkspace
            | Self::AccountChanged
            | Self::EmailAlreadyVerified
            | Self::NoSecondFactor
            | Self::PasswordAlreadySet
            | Self::ProviderAlreadyLinked
            | Self::IdentityInUse => Category::Conflict,
            Self::WrongCode
            | Self::CodeExpired
            | Self::SetupExpired
            | Self::SecondFactorMandatory
            | Self::ProviderAddressMissing
            | Self::LastIdentity => Category::BusinessRule,
            Self::SessionNotFound | Self::ProviderNotFound | Self::IdentityNotFound => {
                Category::NotFound
            }
            Self::ProviderUnavailable(_) => Category::Unavailable,
            Self::Limit(error) => error.category(),
            Self::Request(error) => error.category(),
            Self::Internal(error) => error.category(),
        }
    }

    fn detail(&self) -> Option<String> {
        match self {
            Self::TermsVersionNotCurrent => Some(
                "The request names, as `terms_version`, the version of the terms of service \
                 that the capabilities give, or none while they give none: read them again."
                    .to_owned(),
            ),
            Self::OwnsSharedWorkspace => {
                Some("You own a workspace that has other members.".to_owned())
            }
            Self::AccountChanged => Some(
                "Another request changed the account while it was being deleted; send the \
                 deletion again."
                    .to_owned(),
            ),
            Self::WrongCode => Some("The code is wrong: check it and type it again.".to_owned()),
            Self::CodeExpired => Some(
                "The code's 10 minutes have passed, or a newer one replaced it: ask for another."
                    .to_owned(),
            ),
            Self::InvalidResetCode => Some(
                "The code isn't one sent to the address, or its 10 minutes have passed, or a \
                 reset used one of the address's codes: ask for another."
                    .to_owned(),
            ),
            Self::SetupExpired => Some(
                "The setup's 15 minutes have passed, or another confirmation ended it: start \
                 another."
                    .to_owned(),
            ),
            Self::InvalidChallenge => {
                Some("The sign-in's 5 minutes have passed, or it ended: sign in again.".to_owned())
            }
            Self::SecondFactorRequired => Some(
                "The account has an authenticator app: the request must also hold the app's \
                 code, or a recovery code."
                    .to_owned(),
            ),
            Self::SecondFactorMissing => Some(
                "The account has an authenticator app: send its code, or a recovery code, with \
                 the reset code."
                    .to_owned(),
            ),
            Self::SecondFactorMandatory => Some(
                "The deployment requires a second factor: set up another app, which replaces this \
                 one."
                    .to_owned(),
            ),
            Self::ProviderCodeRejected => Some(
                "The provider refused the code: sign in through it again, since a code works \
                 once, for a few minutes."
                    .to_owned(),
            ),
            Self::ProviderAddressMissing => Some(
                "The provider gave no email address that an account can hold: give your \
                 account at the provider a valid one, or register with a password."
                    .to_owned(),
            ),
            Self::ProviderProofRejected => Some(
                "The provider refused the code: go through its authorization again, since a code \
                 works once, for a few minutes."
                    .to_owned(),
            ),
            Self::WrongIdentity => Some(
                "The provider's account isn't linked to yours: sign in to it through the one you \
                 linked."
                    .to_owned(),
            ),
            Self::Request(error) => error.detail(),
            other => other.identity_detail().map(str::to_owned),
        }
    }

    fn errors(&self) -> Option<Vec<FieldError>> {
        match self {
            Self::Request(error) => error.errors(),
            _ => None,
        }
    }

    /// The wrapped error's, such as a disabled feature's hour (OPS-04).
    fn retry_after_seconds(&self) -> u32 {
        match self {
            Self::Limit(error) => error.retry_after_seconds(),
            Self::Request(error) => error.retry_after_seconds(),
            Self::Internal(error) => error.retry_after_seconds(),
            // A provider that fails seldom recovers within the second.
            Self::ProviderUnavailable(_) => 30,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use platform::errors::ErrorCode;

    use super::AuthError;

    #[test]
    fn err_09_the_detail_of_a_wrong_code_holds_on_a_setup_s_confirmation_too() {
        // An authenticator app shows its code, which no route sends again (AUTH-056), so the
        // detail asks for no other code, as an email's codes would let it (AUTH-032, AUTH-052).
        assert_eq!(
            AuthError::WrongCode.detail().as_deref(),
            Some("The code is wrong: check it and type it again.")
        );
    }
}
