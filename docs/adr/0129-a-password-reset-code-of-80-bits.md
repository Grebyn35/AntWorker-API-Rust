# ADR-0129: A password reset proves the address with a code of 80 bits

## Context

A password reset proves that its requester reads the account's email, and sets the password on that proof. Its code has to resist guessing, and no one who knows the address may be able to keep its owner from resetting, by filling a limit that the owner's attempts count in.

Two alternatives lost:

- A code of 6 digits, as a verification code is. Its checks would need a count of the address from every client address, small enough to bound guessing, such as 10 a day, which 10 requests a day from anyone who knows the address would fill, keeping its owner from resetting on every device.
- A link that holds a token of 256 bits. It would need no limit, but it needs the address of a client's page, which the API doesn't know and a desktop client hasn't.

## Decision

- A reset code is 16 characters of Crockford's base32 alphabet, 80 random bits, which lasts 10 minutes and works once (AUTH-036, AUTH-037).
- A confirmation's checks of the reset code count only per address from each client address, 5 per 15 minutes, and no count of the address from every client address is kept (AUTH-039). With an authenticator app, a confirmation whose reset code matched, and that carries a second factor's code, counts in the bucket of the user's completions of a sign-in too (AUTH-061).
- Asking for a reset counts 3 per 10 minutes per address, a window at most as long as a code lasts (AUTH-035).
- Each request's code is its own, beside the account's other codes that last, and a retry of the job that sends one makes a code beside the failed attempt's, rather than in its place, as ADR-0128 lets a module's spec choose (AUTH-036).

## Consequences

- No guess at the reset code from another client address refuses the owner's confirmation, while each guess that the limits let through costs a password hash, and 80 bits leave guessing hopeless, as the auth spec's Password reset reckons.
- For an account with an authenticator app, someone who holds its password and completes sign-ins with wrong codes, with no device token, fills the bucket that the owner's confirmation counts in too, and so refuses it for up to a day (AUTH-061).
- A full bucket of requests leaves the owner a working code: the bucket let at most 3 through in a window no longer than a code lasts, and each code works beside the others until a reset uses one.
- The account holds a few codes that last at once, any of which resets the password, and a reset deletes them all (AUTH-037).
- A code is longer to type than 6 digits, so its email shows it in four groups of four, and a confirmation reads it without regard to case or its hyphens.

## Status

Accepted.
