# ADR-0279: A sign-in through a provider brings each device token that the device holds

## Context

A device token is valid for one address of one account (ADR-0079), and a browser keeps each account's token in a cookie of its own, named for the account's email (ADR-0080). A sign-in with a password names its email in its body, so a client that keeps its tokens itself, as a desktop app does, sends the token of that email. A sign-in through a provider names no account: the exchange at the provider names it, once the request that brings the token has been sent. A browser's request brings each cookie that the browser holds for the API's host, and the sign-in reads the one named for the account's email once the exchange has named the account. The body took one token, `device_token`, so a client that keeps its tokens, once two accounts had signed in on its device, could bring the account's token only by guessing which account would sign in.

A sign-in through a provider that brings no valid token still succeeds, as one from a device that the account hasn't used. For an account with an authenticator app, its challenge then holds no device token, so the challenge's completion counts in its user's bucket rather than in a token's (AUTH-061), and someone who holds the account's password can fill that bucket. And the device's last token stays valid, unused, until it expires, beside the next.

ADR-0231 made each length, pattern and closed set that the document gives a field of a JSON request body a bound that the body's conversion refuses, at the field. No request body held a list then. This decision changes that one point for a list, where its refusals are named, and the rest of ADR-0231 stands.

The alternatives were:

- **The client chooses**, such as the token of the account that last signed in through the provider. It chooses wrong whenever two accounts on the device use one provider.
- **No token** with a sign-in through a provider, which the contract would say. A client that isn't a browser would then never get what AUTH-061 gives a known device there.
- **One token for the device**, valid for every account that signs in on it. A sign-in ends the token that it uses (AUTH-019), so a thief who signed in to their own account with a device's stolen token would end it for every account of the device.
- **A list for every sign-in**, the password's among them. The client of a sign-in with a password knows the email before it sends, and keeps each token beside its account in any case, since each sign-in returns the one that replaces that account's.

## Decision

A sign-in through a provider takes `device_tokens`, each device token that the device holds, up to 20, in place of `device_token`. Once the exchange has named the account, the sign-in uses the first of them, in their order, that is valid for the account's email, and the others count as none (AUTH-111). A body whose list holds no token, or that gives none, reads a browser's cookie of the account's email, as a body without a token did (AUTH-015). A sign-in with a password keeps its one `device_token`.

The conversion refuses each token of the list that is outside its bounds at its place in the list, such as `/device_tokens/0`, and a list of more than 20 with `too_many` at the field alone, checking none of its tokens, as a filter refuses more values than it takes (PLATFORM-088). So one answer names no more of a list's items than the list takes (API-10).

The lookup is one query, which matches the list's hashes against the tokens of the account's email alone, so no row of another account's token that the list holds comes back. Twenty bounds that query and the list: a person's own accounts, and those of the people who share their device, each hold one token there, and a device that holds more is the case of the third consequence below.

## Consequences

- A client that keeps its tokens brings, with a sign-in through a provider, what a browser's cookies bring: the token of the account that signs in, whichever of the device's accounts it is.
- A client keeps each token beside the account that it was issued for, which the session's `user_id` names, with the email that a sign-in with a password sends, and replaces it with the next that the API returns for that account.
- A device that holds the tokens of more than 20 accounts brings 20 of them, and a sign-in through a provider to an account whose token it leaves out counts as one from a device that the account hasn't used.
- The body of a sign-in through a provider is the first request body of the API that takes a list, so API-10's generated test reads a list's items and its `maxItems`.
- `/v1` takes the list in place of the field, which no final release held (API-18).

## Status

Accepted.
