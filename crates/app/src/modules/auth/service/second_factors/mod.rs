//! Second factors (ADR-0134): reading a user's, setting up an authenticator app and confirming the
//! setup, new recovery codes and removing the app; in `completion.rs`, a sign-in's challenge and
//! its completion with a code; in `checks.rs`, the check of a code, which a completion, a
//! re-authentication, a change of the password and a reset go through; and in `removal.rs`, the
//! operator's removal of a lost app (AUTH-054 to AUTH-072, the auth spec's "Second factors").

mod checks;
mod completion;
// part: superadmins
mod presence;
// end part: superadmins
mod removal;

use platform::{
    authn::Principal,
    db::{Database, UnitOfWork},
    encryption::{Binding, Keyring},
    errors::Internal,
    events::UserEvent,
    jobs::JobScope,
    rate_limit::{Checked, RateLimits},
    types::{Client, EmailAddress, Secret, Timestamp, UserId},
};

pub(crate) use completion::{Challenge, Completion};
// part: superadmins
pub(crate) use presence::has_authenticator_app;
// end part: superadmins
pub(crate) use removal::{Removal, remove_second_factor};

use self::checks::{count, recovery_hash};
use super::{Auth, buckets, reauthentication};
use crate::modules::{
    PRODUCT,
    audit::{self as audit_log, Entry},
    auth::{
        audit,
        emails::{FactorChange, FactorChangedEmail},
        error::AuthError,
        events::{
            RECOVERY_CODES_ISSUED, SECOND_FACTOR_ENABLED, SECOND_FACTOR_REMOVED,
            SecondFactorsChanged,
        },
        metrics::{self, FactorCheck},
        model::{AppCode, AppSecret, RecoveryCode, STEP_SECONDS},
        repo::second_factors as factors,
    },
};

/// How long a setup lasts, in minutes: what installing an app may take (AUTH-055).
const SETUP_MINUTES: i32 = 15;

/// How many recovery codes each set holds (AUTH-056, AUTH-063).
const RECOVERY_CODES: usize = 10;

/// The tables and the column whose rows' secrets the key ring seals (SEC-02).
const APPS: &str = "totp_factors";
const SETUPS: &str = "totp_setups";
const SECRET: &str = "secret";

/// A user's second factors, as they read them (AUTH-054).
pub(crate) struct SecondFactors {
    /// Their authenticator app: when its setup was confirmed, and when the last step whose code
    /// it accepted began.
    pub(crate) app: Option<(Timestamp, Timestamp)>,
    /// How many of their recovery codes still work.
    pub(crate) recovery_codes_left: i64,
}

/// A setup of an app, as its answer shows it once (AUTH-055).
pub(crate) struct Setup {
    /// The secret, in base32.
    pub(crate) secret: Secret<String>,
    /// The `otpauth://totp/` URI that holds it.
    pub(crate) uri: Secret<String>,
    /// When the setup expires.
    pub(crate) expires_at: Timestamp,
}

impl Auth {
    /// The caller's second factors (AUTH-054).
    pub(crate) async fn second_factors(
        &self,
        client: &Client,
        principal: &Principal,
    ) -> Result<SecondFactors, AuthError> {
        let user_id = principal.user_id();
        let mut uow = self.database.begin(client, Some(principal)).await?;
        let app = factors::app(&mut uow, user_id).await?;
        let recovery_codes_left = factors::count_recovery_codes(&mut uow, user_id).await?;
        drop(uow);
        let app = app
            .map(|app| Ok::<_, Internal>((app.created_at, step_start(app.last_used_step)?)))
            .transpose()?;
        Ok(SecondFactors {
            app,
            recovery_codes_left,
        })
    }

    /// Starts a setup of an app for the caller, once their session proved who they are within
    /// the last 5 minutes, in place of the setup before it, at the user's turn, so two setups
    /// take turns (AUTH-055, DATA-20).
    pub(crate) async fn start_setup(
        &self,
        client: &Client,
        principal: &Principal,
    ) -> Result<Setup, AuthError> {
        let user_id = principal.user_id();
        let mut uow = self.database.begin(client, Some(principal)).await?;
        reauthentication::require_recent_proof(&mut uow, principal).await?;
        let address = reauthentication::take_turn(&mut uow, principal).await?;
        let secret = AppSecret::generate()?;
        let id = factors::new_id(&mut uow).await?;
        let sealed = self
            .keyring
            .seal(&Binding::new(SETUPS, SECRET, id), secret.bytes())?;
        let expires_at =
            factors::replace_setup(&mut uow, user_id, id, &sealed, SETUP_MINUTES).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::SECOND_FACTOR_SETUP_STARTED, audit::SECOND_FACTOR, id),
        )
        .await?;
        uow.commit().await?;
        Ok(Setup {
            secret: Secret::new(secret.base32()),
            uri: Secret::new(secret.uri(PRODUCT, address.email.as_str())),
            expires_at,
        })
    }

    /// Confirms the caller's setup with a code of its secret: the app becomes theirs, in place of
    /// any before it, with ten new recovery codes, which it returns, and their streams are told
    /// (AUTH-056, AUTH-110).
    pub(crate) async fn confirm_setup(
        &self,
        limits: &RateLimits,
        client: &Client,
        principal: &Principal,
        code: AppCode,
    ) -> Result<Vec<RecoveryCode>, AuthError> {
        let user_id = principal.user_id();
        let checked = count(
            limits,
            buckets::SECOND_FACTOR_CHECK,
            user_id.uuid().as_bytes(),
        )
        .await?;
        let mut uow = self.database.begin(client, Some(principal)).await?;
        let address = reauthentication::take_turn(&mut uow, principal).await?;
        let setup = factors::lasting_setup(&mut uow, user_id)
            .await?
            .ok_or(AuthError::SetupExpired)?;
        let secret = AppSecret::from_bytes(
            self.keyring
                .open(&Binding::new(SETUPS, SECRET, setup.id), &setup.secret)?
                .expose(),
        )?;
        let now = factors::now(&mut uow).await?;
        let Some(step) = secret.accepts(&code, now, None)? else {
            metrics::factor_check(FactorCheck::WrongCode);
            return Err(self
                .wrong_factor(uow, principal.audit_scope(), user_id, AuthError::WrongCode)
                .await?);
        };
        metrics::factor_check(FactorCheck::Passed);
        // Of two confirmations of one setup, the second waits for the first's turn, then finds
        // the setup gone.
        if !factors::claim_setup(&mut uow, user_id, setup.id).await? {
            return Err(AuthError::SetupExpired);
        }
        let id = factors::new_id(&mut uow).await?;
        let sealed = self
            .keyring
            .seal(&Binding::new(APPS, SECRET, id), secret.bytes())?;
        factors::replace_app(&mut uow, user_id, id, &sealed, step).await?;
        let codes = self.issue_recovery_codes(&mut uow, user_id).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::SECOND_FACTOR_ENABLED, audit::SECOND_FACTOR, id),
        )
        .await?;
        self.tell_factor_changed(
            &mut uow,
            principal.job_scope(),
            address.email,
            (FactorChange::AppAdded, &checked),
        )
        .await?;
        publish(&mut uow, &SECOND_FACTOR_ENABLED, user_id).await?;
        uow.commit().await?;
        Ok(codes)
    }

    /// Replaces the caller's recovery codes with ten new ones, which it returns, once their
    /// session proved who they are within the last 5 minutes, and tells their streams (AUTH-063,
    /// AUTH-110).
    pub(crate) async fn new_recovery_codes(
        &self,
        limits: &RateLimits,
        client: &Client,
        principal: &Principal,
    ) -> Result<Vec<RecoveryCode>, AuthError> {
        let user_id = principal.user_id();
        // Each sends the address an email (SEC-13).
        let checked = limits
            .check(buckets::SECOND_FACTOR_CHANGE, user_id.uuid().as_bytes())
            .await?;
        let mut uow = self.database.begin(client, Some(principal)).await?;
        reauthentication::require_recent_proof(&mut uow, principal).await?;
        let address = reauthentication::take_turn(&mut uow, principal).await?;
        if !factors::has_app(&mut uow, user_id).await? {
            return Err(AuthError::NoSecondFactor);
        }
        let codes = self.issue_recovery_codes(&mut uow, user_id).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::RECOVERY_CODES_ISSUED, audit::USER, user_id.uuid()),
        )
        .await?;
        self.tell_factor_changed(
            &mut uow,
            principal.job_scope(),
            address.email,
            (FactorChange::CodesReplaced, &checked),
        )
        .await?;
        publish(&mut uow, &RECOVERY_CODES_ISSUED, user_id).await?;
        uow.commit().await?;
        Ok(codes)
    }

    /// Removes the caller's app, with their recovery codes and their sign-in challenges, once
    /// their session proved who they are within the last 5 minutes, and tells their streams;
    /// without an app, it changes nothing (AUTH-064, AUTH-069, AUTH-110). While the deployment
    /// requires a second factor, it refuses once its bucket has counted it, before it reads the
    /// proof, since the app may only be replaced, whatever the proof (AUTH-071).
    pub(crate) async fn remove_app(
        &self,
        limits: &RateLimits,
        client: &Client,
        principal: &Principal,
    ) -> Result<(), AuthError> {
        let user_id = principal.user_id();
        // Each sends the address an email, as new recovery codes do, whose bucket it shares
        // (SEC-13).
        let checked = limits
            .check(buckets::SECOND_FACTOR_CHANGE, user_id.uuid().as_bytes())
            .await?;
        if self.settings.second_factor_required {
            return Err(AuthError::SecondFactorMandatory);
        }
        let mut uow = self.database.begin(client, Some(principal)).await?;
        reauthentication::require_recent_proof(&mut uow, principal).await?;
        let address = reauthentication::take_turn(&mut uow, principal).await?;
        let Some(id) = factors::delete_app(&mut uow, user_id).await? else {
            return Ok(());
        };
        factors::delete_recovery_codes(&mut uow, user_id).await?;
        factors::delete_challenges(&mut uow, user_id).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::SECOND_FACTOR_REMOVED, audit::SECOND_FACTOR, id),
        )
        .await?;
        self.tell_factor_changed(
            &mut uow,
            principal.job_scope(),
            address.email,
            (FactorChange::AppRemoved, &checked),
        )
        .await?;
        publish(&mut uow, &SECOND_FACTOR_REMOVED, user_id).await?;
        uow.commit().await?;
        Ok(())
    }

    /// Ten new recovery codes of `user_id`'s, whose hashes replace those before them (AUTH-062).
    async fn issue_recovery_codes(
        &self,
        uow: &mut UnitOfWork,
        user_id: UserId,
    ) -> Result<Vec<RecoveryCode>, Internal> {
        let codes = (0..RECOVERY_CODES)
            .map(|_| RecoveryCode::generate())
            .collect::<Result<Vec<_>, _>>()?;
        let hashes: Vec<Vec<u8>> = codes
            .iter()
            .map(|code| recovery_hash(user_id, code).to_vec())
            .collect();
        factors::replace_recovery_codes(uow, user_id, &hashes).await?;
        Ok(codes)
    }

    /// Enqueues in `uow` the email that tells `to` its account's second factor changed, while
    /// email is on, with the proof that a per-action limit counted the change (AUTH-068, SEC-13).
    async fn tell_factor_changed(
        &self,
        uow: &mut UnitOfWork,
        scope: JobScope,
        to: EmailAddress,
        (change, checked): (FactorChange, &Checked),
    ) -> Result<(), Internal> {
        if !self.mail.is_on() {
            return Ok(());
        }
        let email = FactorChangedEmail { to, change }.render()?;
        self.mail.send(uow, scope, email, checked).await
    }
}

/// Publishes `event`, a change of `user_id`'s second factors that they made, to their own
/// streams (AUTH-110).
async fn publish(
    uow: &mut UnitOfWork,
    event: &UserEvent<SecondFactorsChanged>,
    user_id: UserId,
) -> Result<(), Internal> {
    uow.publish_to_user(event, user_id, &SecondFactorsChanged { user_id })
        .await
}

/// When the step `step` began.
fn step_start(step: i64) -> Result<Timestamp, Internal> {
    let at = time::OffsetDateTime::from_unix_timestamp(step * STEP_SECONDS)
        .map_err(|_| Internal::new("an app's last used step is out of range"))?;
    Ok(Timestamp::from_database(at))
}

/// Refuses `keyring` when it lacks a version under which an app's secret, or a lasting setup's,
/// is stored, naming the version, so `serve` starts only with a ring that opens every secret it
/// may read (AUTH-066).
pub(in crate::modules::auth::service) async fn refuse_missing_versions(
    database: &Database,
    keyring: &Keyring,
) -> Result<(), Internal> {
    // Startup has no request, so its unit of work, which writes nothing and so records no
    // client, names the loopback address.
    let startup = Client {
        ip: std::net::Ipv4Addr::LOCALHOST.into(),
        user_agent: None,
    };
    let mut uow = database.begin(&startup, None).await?;
    let versions = factors::stored_key_versions(&mut uow).await?;
    drop(uow);
    match versions
        .into_iter()
        .find(|version| !keyring.holds(*version))
    {
        Some(version) => Err(Internal::new(format!(
            "ENCRYPTION_KEYS lacks version {version}, under which a stored secret is encrypted: \
             add it back, and remove it once no stored secret needs it"
        ))),
        None => Ok(()),
    }
}
