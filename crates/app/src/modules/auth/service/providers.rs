//! Signing in, registering and re-authenticating through an OAuth provider (AUTH-073 to AUTH-080,
//! AUTH-099 to AUTH-101, the auth spec's "Signing in through a provider").

use platform::{
    authn::{AuditScope, Principal},
    db::UnitOfWork,
    errors::{self, Internal, RequestError},
    rate_limit::{Checked, RateLimits},
    types::{Client, EmailAddress, Secret, UserId},
};

use super::{Auth, Device, SignedIn, buckets, reauthentication::take_turn};
use crate::modules::{
    accounts::{self, Address, Creation, DisplayName, TermsVersion},
    audit::{self as audit_log, Entry},
    auth::{
        audit::{self, LinkedProvider, ThroughProvider},
        error::AuthError,
        metrics,
        model::{FactorProof, Required, Session, Tokens},
        providers::{self, Exchange, Found, Identity, On, ProviderError},
        repo,
    },
};

/// What a request exchanges at a provider: the code that the provider's authorization gave, the
/// verifier of its PKCE challenge, and the redirect URI that received the code (AUTH-073).
pub(crate) struct Grant {
    pub(crate) code: Secret<String>,
    pub(crate) verifier: Secret<String>,
    pub(crate) redirect_uri: String,
}

/// A sign-in through a provider: the provider that its `provider` names, its grant, the device,
/// and the device tokens that its body gives (AUTH-073, AUTH-111).
pub(crate) struct ProviderSignIn {
    pub(crate) provider: String,
    pub(crate) grant: Grant,
    pub(crate) device: Device,
    /// The device tokens that the body gives, of which the sign-in uses the first, in their
    /// order, that is valid for the account's email (AUTH-111).
    pub(crate) device_tokens: Vec<Secret<String>>,
    /// A browser's device tokens, by the names of their cookies after `__Host-`, of which the
    /// sign-in reads the account's email's when `device_tokens` is empty (AUTH-015).
    pub(crate) device_cookies: Vec<(String, Secret<String>)>,
    /// The version of the terms of service that the user was shown, if any, which a sign-in that
    /// registers names (AUTH-107).
    pub(crate) terms: Option<TermsVersion>,
}

/// How long an exchange at a provider may take, its token's request and the reads of the identity,
/// so that a provider that hangs answers 503 `auth.provider_unavailable`, and is counted, within
/// its route's 10 seconds (AUTH-077, PLATFORM-042).
const EXCHANGE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(6);

/// How long a provider may take to let go of the token after the exchange, within the same 10
/// seconds (AUTH-079).
const DISCARD_DEADLINE: std::time::Duration = std::time::Duration::from_secs(2);

/// The longest a name of a new account is, cut from its address (AUTH-074).
const NAME_MAX_CHARS: usize = 100;

impl Auth {
    /// Signs in through a provider, registering when no account is linked to the provider's
    /// subject and none holds its address, unless the terms of service that it names refuse it
    /// (AUTH-107), once a registration that sends the address a code has counted in the
    /// address's bucket (AUTH-073 to AUTH-076, AUTH-029, AUTH-099).
    pub(crate) async fn sign_in_through(
        &self,
        limits: &RateLimits,
        client: &Client,
        input: ProviderSignIn,
    ) -> Result<SignedIn, AuthError> {
        let (provider, identity) = self.identify(&input.provider, &input.grant).await?;
        // A registration that sends no code needs no count, and so holds no proof of one.
        let mut counted = self.counted_address(&identity).is_none();
        let mut checked = None;
        loop {
            let mut uow = self.database.begin(client, None).await?;
            if let Some(user) = linked(&mut uow, provider, &identity).await? {
                return self.sign_in_linked(uow, user, &identity, input).await;
            }
            // The sign-in registers, so it names the terms in force, before its address's bucket
            // counts it (AUTH-107).
            self.names_terms_in_force(input.terms.as_ref())?;
            if counted {
                return self
                    .register_through(uow, provider, identity, (input, checked.as_ref()))
                    .await;
            }
            // The sign-in registers, sending a code to the address that the provider doesn't
            // prove, so it counts in that address's bucket of registrations, as a registration
            // with a password does (AUTH-029), with nothing written, since whether it registers
            // decides whether the bucket counts it, so a linked account's sign-ins never fill it
            // (ARCH-11). It then reads again in a new unit of work (AUTH-099).
            drop(uow);
            if let Some(email) = self.counted_address(&identity) {
                checked = Some(
                    limits
                        .check(buckets::REGISTRATION_EMAIL, email.as_str().as_bytes())
                        .await?,
                );
            }
            counted = true;
        }
    }

    /// The address whose bucket of registrations a registration of `identity` counts in: the one
    /// that its provider gives without proving it, to which the registration sends a code while
    /// email is on (AUTH-029).
    fn counted_address(&self, identity: &Identity) -> Option<EmailAddress> {
        given_address(identity).filter(|_| self.mail.is_on() && !identity.proved)
    }

    /// Signs in to `user`'s account, whose provider identity holds the subject, as a sign-in with
    /// a password does, proving its address when the provider is the address's authority
    /// (AUTH-073, AUTH-075).
    async fn sign_in_linked(
        &self,
        mut uow: UnitOfWork,
        user: (UserId, Address),
        identity: &Identity,
        input: ProviderSignIn,
    ) -> Result<SignedIn, AuthError> {
        let (user_id, address) = user;
        // The password identity, as a sign-in with the password locks it, so the user's sign-ins
        // take turns whatever their ways in (AUTH-008, DATA-20).
        repo::password_identity_for_update(&mut uow, user_id).await?;
        if identity.proved
            && !address.verified
            && given_address(identity).as_ref() == Some(&address.email)
        {
            accounts::verify_email(&mut uow, user_id).await?;
            audit_log::record(
                &mut uow,
                AuditScope::attempt(user_id),
                Entry::new(audit::EMAIL_VERIFIED, audit::USER, user_id.uuid()),
            )
            .await?;
            accounts::publish_verified(&mut uow, user_id).await?;
        }
        let trusted = self
            .trusted_in(
                &mut uow,
                &address.email,
                &input.device_tokens,
                &input.device_cookies,
            )
            .await?;
        if repo::second_factors::has_app(&mut uow, user_id).await? {
            let challenge = self
                .challenge(&mut uow, user_id, &input.device, trusted.as_ref())
                .await?;
            uow.commit().await?;
            return Ok(SignedIn::Challenged(challenge));
        }
        let (principal, session, tokens) = self
            .replace_session(&mut uow, user_id, &input.device)
            .await?;
        let device = self
            .issue_device_token(&mut uow, user_id, trusted.as_ref())
            .await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::DEVICE_TOKEN_ISSUED, audit::DEVICE_TOKEN, device.id),
        )
        .await?;
        let session = self.answer(&mut uow, session).await?;
        uow.commit().await?;
        Ok(SignedIn::Session(Box::new((session, tokens, device))))
    }

    /// Registers a user through `provider`, with the address and the name that it gives, a
    /// provider identity that holds its subject, a first session and a device token, unless an
    /// account holds the address (AUTH-074 to AUTH-076). `checked` is the proof that the bucket
    /// of an address that the provider doesn't prove counted the registration, while email is on,
    /// which the code that it sends there takes (AUTH-029, SEC-13).
    async fn register_through(
        &self,
        mut uow: UnitOfWork,
        provider: &On,
        identity: Identity,
        (input, checked): (ProviderSignIn, Option<&Checked>),
    ) -> Result<SignedIn, AuthError> {
        let email = identity
            .email
            .as_deref()
            .and_then(|email| EmailAddress::parse(email).ok())
            .ok_or(AuthError::ProviderAddressMissing)?;
        let name = name(identity.name.as_deref(), &email)?;
        let user_id = match accounts::create(&mut uow, &email, &name).await? {
            Creation::Created(id) => id,
            Creation::EmailInUse => return Err(AuthError::EmailInUse),
        };
        // A link of the subject that committed since the sign-in read that no account held it
        // took it: the client signs in again, into that account (AUTH-099).
        repo::insert_provider_identity(&mut uow, user_id, provider.key, &identity.subject)
            .await?
            .ok_or(AuthError::IdentityInUse)?;
        if identity.proved {
            accounts::verify_email(&mut uow, user_id).await?;
        }
        let (principal, session, tokens) =
            self.start_session(&mut uow, user_id, &input.device).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::detailed(
                audit::USER_REGISTERED,
                audit::USER,
                user_id.uuid(),
                ThroughProvider::new(Some(provider.key)),
            ),
        )
        .await?;
        self.accept_terms_in_force(&mut uow, principal.audit_scope(), user_id)
            .await?;
        let device = self.issue_device_token(&mut uow, user_id, None).await?;
        if !identity.proved
            && let Some(checked) = checked
        {
            self.enqueue_code(&mut uow, &principal, checked).await?;
        }
        // part: files
        if let Some(picture) = provider.picture(&identity) {
            accounts::copy_picture(&mut uow, &principal, picture).await?;
        }
        // end part: files
        uow.commit().await?;
        let required = Required {
            email_to_verify: (self.mail.is_on() && !identity.proved).then_some(email),
            second_factor_setup: self.settings.second_factor_required,
        };
        Ok(SignedIn::Session(Box::new((
            session.answer(required, false),
            tokens,
            device,
        ))))
    }

    /// Re-authenticates the session that authenticated the caller through `provider`, when the
    /// provider's subject is the caller's, with the second factor's code of an account that has
    /// one, and answers it, or records a subject that isn't theirs (AUTH-080, AUTH-101).
    pub(crate) async fn reauthenticate_through(
        &self,
        limits: &RateLimits,
        client: &Client,
        principal: &Principal,
        (provider, grant): (&str, Grant),
        proof: Option<FactorProof>,
    ) -> Result<(Session, Tokens), AuthError> {
        let user_id = principal.user_id();
        self.count_signed_in_check(limits, principal, proof.as_ref())
            .await?;
        let checked = limits
            .check(buckets::PASSWORD_CHECK, user_id.uuid().as_bytes())
            .await?;
        let (provider, identity) = self.identify_signed_in(provider, &grant).await?;
        let mut uow = self.database.begin(client, Some(principal)).await?;
        take_turn(&mut uow, principal).await?;
        let subject = repo::provider_subject(&mut uow, user_id, provider.key).await?;
        if subject.as_deref() != Some(identity.subject.as_str()) {
            audit_log::record(
                &mut uow,
                principal.audit_scope(),
                Entry::detailed(
                    audit::IDENTITY_CHECK_FAILED,
                    audit::USER,
                    user_id.uuid(),
                    LinkedProvider::new(provider.key),
                ),
            )
            .await?;
            uow.commit().await?;
            return Err(AuthError::WrongIdentity);
        }
        let mut uow = self
            .check_signed_in_factor(uow, principal, (proof.as_ref(), &checked))
            .await?;
        let (session, tokens) = self.proved(&mut uow, principal).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::detailed(
                audit::SESSION_REAUTHENTICATED,
                audit::SESSION,
                session.id.uuid(),
                ThroughProvider::new(Some(provider.key)),
            ),
        )
        .await?;
        let session = self.answer(&mut uow, session).await?;
        uow.commit().await?;
        Ok((session, tokens))
    }

    /// The provider that `id` names, and the identity that `grant`'s code gives there, as
    /// [`Auth::identify`] reads it, for a signed-in caller: a code that the provider refuses proves
    /// nothing, and the session still authenticates its requests, so it answers 403 rather than
    /// 401, as a wrong password does (AUTH-080, AUTH-087, the auth spec's "Re-authentication").
    pub(super) async fn identify_signed_in(
        &self,
        id: &str,
        grant: &Grant,
    ) -> Result<(&On, Identity), AuthError> {
        match self.identify(id, grant).await {
            Err(AuthError::ProviderCodeRejected) => Err(AuthError::ProviderProofRejected),
            identified => identified,
        }
    }

    /// The provider that `id` names, and the identity that `grant`'s code gives there, which its
    /// exchange reads before any unit of work opens, and counts in `auth.provider_exchanges`
    /// (AUTH-077 to AUTH-079, AUTH-100).
    async fn identify(&self, id: &str, grant: &Grant) -> Result<(&On, Identity), AuthError> {
        let provider = match self.providers.find(id) {
            Found::On(provider) => provider,
            Found::Off => return Err(RequestError::FeatureDisabled.into()),
            Found::Unknown => return Err(AuthError::ProviderNotFound),
        };
        // The request's conversion refused a redirect URI that none of the provider's clients
        // lists (AUTH-078).
        let client = provider.client_for(&grant.redirect_uri).ok_or_else(|| {
            Internal::new("a grant's redirect URI that none of its provider's clients lists")
        })?;
        let exchange = Exchange {
            client,
            code: &grant.code,
            verifier: &grant.verifier,
            redirect_uri: &grant.redirect_uri,
        };
        // The token is kept outside the exchange's future, so the provider lets go of it whatever
        // ends the exchange, the deadline included (AUTH-079).
        let mut token = None;
        let exchanged = async {
            let got = provider.token(&self.outbound, &exchange).await?;
            let token = token.insert(got);
            provider.identify(&self.outbound, token).await
        };
        let identified = tokio::select! {
            identified = exchanged => identified,
            () = self.clock.sleep(EXCHANGE_DEADLINE) => Err(ProviderError::Unavailable(format!(
                "no identity within {} seconds",
                EXCHANGE_DEADLINE.as_secs()
            ))),
        };
        if let Some(token) = token {
            self.discard(provider, client, &token).await;
        }
        let outcome = match &identified {
            Ok(_) => metrics::Exchange::Succeeded,
            Err(ProviderError::Rejected) => metrics::Exchange::Rejected,
            Err(ProviderError::Unavailable(_)) => metrics::Exchange::Unavailable,
        };
        metrics::exchange(provider.key, outcome);
        match identified {
            Ok(identity) => Ok((provider, identity)),
            Err(ProviderError::Rejected) => Err(AuthError::ProviderCodeRejected),
            Err(ProviderError::Unavailable(cause)) => Err(AuthError::ProviderUnavailable(
                Internal::new(format!("{}: {cause}", provider.key)),
            )),
        }
    }
}

impl Auth {
    /// Lets `provider` go of `token`, within its own deadline, after the exchange's: a deletion
    /// that fails, or that doesn't end in time, refuses nothing, and is logged and counted
    /// (AUTH-079, ERR-11).
    async fn discard(&self, provider: &On, client: &providers::Client, token: &Secret<String>) {
        let discarded = tokio::select! {
            discarded = provider.discard(&self.outbound, client, token) => discarded,
            () = self.clock.sleep(DISCARD_DEADLINE) => Err(format!(
                "no answer within {} seconds",
                DISCARD_DEADLINE.as_secs()
            )),
        };
        if let Err(cause) = discarded {
            errors::ignore(&TokenKept(cause), "provider_token_not_deleted");
        }
    }
}

/// A provider's token that wasn't let go of, as its provider asks (AUTH-079).
#[derive(Debug, thiserror::Error)]
#[error("the provider's token wasn't deleted: {0}")]
struct TokenKept(String);

/// The account whose provider identity holds `identity`'s subject, with its address, once the
/// unit of work holds the user's turn, or none (AUTH-073).
async fn linked(
    uow: &mut UnitOfWork,
    provider: &On,
    identity: &Identity,
) -> Result<Option<(UserId, Address)>, AuthError> {
    let Some(user_id) = repo::user_of_subject(uow, provider.key, &identity.subject).await? else {
        return Ok(None);
    };
    // The user's turn, as a deletion of the account takes it first: a sign-in that waited for
    // one finds no user (the auth spec's "Signing in through a provider").
    let Some(address) = accounts::address_for_update(uow, user_id).await? else {
        return Ok(None);
    };
    // The identity again, once the turn came, since a removal of it that the sign-in waited for
    // leaves the subject no account's (AUTH-088).
    let holds = repo::provider_subject(uow, user_id, provider.key)
        .await?
        .is_some_and(|subject| subject == identity.subject);
    Ok(holds.then_some((user_id, address)))
}

/// The address that `identity`'s provider gives, as ACCOUNTS-002 normalizes it, whether or not
/// the provider proves it (AUTH-075).
fn given_address(identity: &Identity) -> Option<EmailAddress> {
    identity
        .email
        .as_deref()
        .and_then(|email| EmailAddress::parse(email).ok())
}

/// The name of an account that registers through a provider: the provider's, which ACCOUNTS-003
/// normalizes, or, without one that it allows, the address's part before its `@`, cut to 100
/// characters (AUTH-074).
fn name(given: Option<&str>, email: &EmailAddress) -> Result<DisplayName, Internal> {
    if let Some(name) = given.and_then(|name| DisplayName::parse(name).ok()) {
        return Ok(name);
    }
    let local: String = email
        .as_str()
        .split('@')
        .next()
        .unwrap_or_default()
        .chars()
        .take(NAME_MAX_CHARS)
        .collect();
    DisplayName::parse(&local)
        .map_err(|_| Internal::new("an address's part before its @ is no display name"))
}
