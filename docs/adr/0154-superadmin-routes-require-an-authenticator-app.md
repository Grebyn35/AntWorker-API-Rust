# ADR-0154: A superadmin's routes require an authenticator app

## Context

Every superadmin must have a second factor (ADR-0063). An operator makes an account a superadmin through the subcommand `superadmin`, and the account's authenticator app can go afterwards: its user removes it (AUTH-064), or an operator does, for a user who lost it (AUTH-072). The question was where the requirement holds.

Two alternatives lost:

- A subcommand that refuses an account without an app. It holds only on the day it runs.
- That subcommand, and a removal of an app that refuses a superadmin's. It would have `auth` know of superadmins, and would leave a superadmin who lost their app no way back in but the operator ending their being one.

## Decision

What authorizes a superadmin's routes is where the requirement holds. A route whose access is `superadmin` serves a superadmin only while their account has an authenticator app, and answers one without it 403 `request.second_factor_setup_required`, whatever `SECOND_FACTOR_REQUIRED` says (SUPERADMINS-005): the answer that a client already handles for a deployment that requires a second factor of every user (AUTH-070). The subcommand so makes a superadmin of an account without an app, which sets one up before its first request as a superadmin.

## Consequences

- Whatever happened to an account since it became a superadmin, no route serves it as a superadmin without an app.
- No removal of an app needs to know of superadmins, and a superadmin whose app was removed is served again once they set one up.
- A client needs no answer of its own for the case: it has the user set an app up, as it does for a deployment that requires one.

## Status

Accepted.
