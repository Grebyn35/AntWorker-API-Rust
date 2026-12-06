//! Device tokens: whether a sign-in's is valid for its email, issuing the next, and the name of
//! the cookie that holds a browser's (AUTH-015, AUTH-019).

use platform::{
    db::UnitOfWork,
    errors::Internal,
    hashing::sha256,
    random,
    types::{Client, EmailAddress, Secret, UserId},
};

use super::{Auth, SignIn};
use crate::modules::{
    accounts,
    auth::{
        error::AuthError,
        model::{DEVICE_COOKIE, DeviceToken},
        repo,
    },
};

/// The kind of the keyed hash of a device token's email.
const DEVICE_TOKEN_EMAIL: &str = "device_token_email";

/// The kind of the keyed hash that names the cookie of an email's device token.
const DEVICE_TOKEN_COOKIE: &str = "device_token_cookie";

/// How many bytes of its keyed hash a cookie's name holds: 64 bits, so that no two of the
/// accounts a browser signs in to share a cookie.
const COOKIE_HASH_BYTES: usize = 8;

impl Auth {
    /// The hash of the sign-in's device token, from its body, or else from the cookie of its
    /// email, when it is valid for the email, read before any limit counts the attempt, since it
    /// decides which limit does, in a unit of work of its own that writes nothing (ARCH-11,
    /// AUTH-015, AUTH-019).
    pub(super) async fn trusted(
        &self,
        client: &Client,
        input: &SignIn,
    ) -> Result<Option<[u8; 32]>, Internal> {
        let Some(token) = self.brought(&input.email, &input.device_token, &input.device_cookies)
        else {
            return Ok(None);
        };
        let mut uow = self.database.begin(client, None).await?;
        let valid = self.valid(&mut uow, &input.email, token).await?;
        drop(uow);
        Ok(valid)
    }

    /// The hash of the first of the device tokens that a sign-in through a provider brought, in
    /// their order, from its body, or else from the cookie of the account's `email`, that is
    /// valid for the email, read in the sign-in's unit of work, once the account is known
    /// (AUTH-111, AUTH-073).
    pub(super) async fn trusted_in(
        &self,
        uow: &mut UnitOfWork,
        email: &EmailAddress,
        device_tokens: &[Secret<String>],
        cookies: &[(String, Secret<String>)],
    ) -> Result<Option<[u8; 32]>, Internal> {
        let brought: Vec<&Secret<String>> = if device_tokens.is_empty() {
            self.cookie_of(email, cookies).into_iter().collect()
        } else {
            device_tokens.iter().collect()
        };
        self.first_valid(uow, email, &brought).await
    }

    /// The device token that a sign-in of `email` brought: `device_token`, or else the one of
    /// `cookies` named for the email (AUTH-015).
    fn brought<'a>(
        &self,
        email: &EmailAddress,
        device_token: &'a Option<Secret<String>>,
        cookies: &'a [(String, Secret<String>)],
    ) -> Option<&'a Secret<String>> {
        device_token
            .as_ref()
            .or_else(|| self.cookie_of(email, cookies))
    }

    /// The device token of `cookies` in the cookie named for `email`, if any (AUTH-015).
    fn cookie_of<'a>(
        &self,
        email: &EmailAddress,
        cookies: &'a [(String, Secret<String>)],
    ) -> Option<&'a Secret<String>> {
        let cookie = self.device_cookie(email);
        cookies
            .iter()
            .find(|(name, _)| *name == cookie)
            .map(|(_, token)| token)
    }

    /// The hash of `token`, when it is a device token of `email` that hasn't expired.
    async fn valid(
        &self,
        uow: &mut UnitOfWork,
        email: &EmailAddress,
        token: &Secret<String>,
    ) -> Result<Option<[u8; 32]>, Internal> {
        self.first_valid(uow, email, &[token]).await
    }

    /// The hash of the first of `tokens`, in their order, that is a device token of `email` that
    /// hasn't expired, read in one query, which matches the tokens of the email alone.
    async fn first_valid(
        &self,
        uow: &mut UnitOfWork,
        email: &EmailAddress,
        tokens: &[&Secret<String>],
    ) -> Result<Option<[u8; 32]>, Internal> {
        if tokens.is_empty() {
            return Ok(None);
        }
        let hashes: Vec<[u8; 32]> = tokens
            .iter()
            .map(|token| sha256(token.expose().as_bytes()))
            .collect();
        let email = self.key.hash(DEVICE_TOKEN_EMAIL, email.as_str().as_bytes());
        let valid = repo::device_tokens_valid(uow, &hashes, &email).await?;
        Ok(hashes.into_iter().find(|hash| {
            valid
                .iter()
                .any(|found| found.as_slice() == hash.as_slice())
        }))
    }

    /// Issues `user_id`'s device a device token for the address that the account holds, ending
    /// the account's expired ones, and the one that hashes to `replaced`, if any, the token the
    /// sign-in used (AUTH-019). `uow` has inserted the account's session, whose foreign key holds
    /// the user's row `FOR KEY SHARE` until it commits, which a change of the address waits for,
    /// so the address read here is the account's until then: a sign-in that found the account by
    /// the address before a change gets a token for the address after it.
    pub(super) async fn issue_device_token(
        &self,
        uow: &mut UnitOfWork,
        user_id: UserId,
        replaced: Option<&[u8; 32]>,
    ) -> Result<DeviceToken, AuthError> {
        let email = accounts::address(uow, user_id)
            .await?
            .ok_or_else(|| {
                Internal::new("the account whose session the unit of work holds is gone")
            })?
            .email;
        repo::end_device_tokens(uow, user_id, replaced.map(<[u8; 32]>::as_slice)).await?;
        let token = Secret::new(random::token()?);
        let (id, expires_at) = repo::insert_device_token(
            uow,
            user_id,
            &self.key.hash(DEVICE_TOKEN_EMAIL, email.as_str().as_bytes()),
            &sha256(token.expose().as_bytes()),
            self.settings.device_tokens,
        )
        .await?;
        Ok(DeviceToken {
            id,
            cookie: self.device_cookie(&email),
            token,
            expires_at,
        })
    }

    /// The name of the cookie, after `__Host-`, that holds a browser's device token for `email`:
    /// one for each account the browser signs in to, so that signing in to one leaves another's
    /// (AUTH-015). It holds part of a keyed hash of the email, so it shows no email.
    fn device_cookie(&self, email: &EmailAddress) -> String {
        let hash = self
            .key
            .hash(DEVICE_TOKEN_COOKIE, email.as_str().as_bytes());
        let hex: String = hash
            .iter()
            .take(COOKIE_HASH_BYTES)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{DEVICE_COOKIE}{hex}")
    }
}
