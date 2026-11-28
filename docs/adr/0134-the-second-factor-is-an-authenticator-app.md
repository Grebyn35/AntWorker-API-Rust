# ADR-0134: A second factor is an authenticator app with recovery codes

## Context

Every user may add a second factor (ADR-0063), and a deployment may require one (ADR-0133). A factor has to work alike in a desktop client and in a browser, and the API depends only on crates whose licenses `deny.toml` allows.

The alternatives lost:

- Passkeys and security keys through WebAuthn as well. The maintained Rust crate for a server, webauthn-rs, is licensed under version 2.0 of the Mozilla Public License, which `deny.toml` doesn't allow; WebAuthn binds each deployment to its domain; and a desktop client reaches it only through its platform's own passkey interfaces, since its webview's origin isn't that domain.
- Text messages, which need a paid provider, and which requirement 6.6.1 of the Application Security Verification Standard (ASVS) allows only beside a stronger factor.
- Codes by email, which ASVS doesn't count as a factor (6.3.6).

## Decision

A second factor is an authenticator app, whose time-based one-time passwords RFC 6238 defines, with ten recovery codes, each of which works once in place of the app's code, for a lost phone (the auth spec's Second factors). For an account with an app, a sign-in, a re-authentication and a change of the password each ask for the app's code, or a recovery code, beside the password, as requirements 6.3.4 and 7.5.1 ask (AUTH-058, AUTH-059, AUTH-065).

## Consequences

- The factor works alike in a desktop client and in a browser, since a client only shows the app's secret at the setup and takes typed codes, and its crate's license is one that `deny.toml` allows.
- The app's secret can't be stored as a hash, since a check computes the codes from it, so it is encrypted under `ENCRYPTION_KEYS`, which the database never holds (SEC-02).
- A user who lost both the app and their recovery codes gets back in only through the operator (ADR-0135).
- Passkeys, security keys and text messages aren't offered.

## Status

Accepted.
