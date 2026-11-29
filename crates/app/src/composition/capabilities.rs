//! The capabilities of the deployment (SYSTEM-001), with what they give of other modules, which
//! `system` may not name (ARCH-05): the OAuth providers, from the registry of `auth`, and the terms
//! of service, as `accounts` reads them.

use platform::mail::Mail;

use super::Config;
use crate::modules::{accounts, auth, system};

/// The capabilities of a deployment with `config`'s settings, whose email `mail` sends.
pub(super) fn of(config: &Config, mail: &Mail) -> system::Capabilities {
    let features = system::Features::new(mail.is_on());
    // part: client_telemetry
    let features = features.client_telemetry(config.client_telemetry.endpoint.is_some());
    // end part: client_telemetry
    system::Capabilities::new(
        features,
        sign_in_providers(&config.providers),
        terms_of_service(config.terms.as_ref()),
    )
}

/// The terms of service that `terms` names, as the capabilities give them, or `None` while the
/// deployment names none (ACCOUNTS-031).
fn terms_of_service(terms: Option<&accounts::Terms>) -> Option<system::TermsOfService> {
    terms.map(|terms| system::TermsOfService {
        version: terms.version().as_str().to_owned(),
        url: terms.url().to_owned(),
    })
}

/// The providers that `providers` configures, as the capabilities endpoint lists them
/// (AUTH-081).
fn sign_in_providers(providers: &auth::Providers) -> Vec<system::SignInProvider> {
    providers
        .listed()
        .into_iter()
        .map(|listed: auth::Listed| system::SignInProvider {
            provider: listed.provider,
            name: listed.name,
            authorization_endpoint: listed.authorization_endpoint,
            scopes: listed.scopes,
            clients: listed
                .clients
                .into_iter()
                .map(|(client_id, redirect_uris)| system::SignInClient {
                    client_id,
                    redirect_uris,
                })
                .collect(),
        })
        .collect()
}
