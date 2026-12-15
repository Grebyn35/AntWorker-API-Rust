# ADR-0282: The session names the address that its account must prove

## Context

With email on, an account that hasn't proved its address is refused everything but what verifying needs (ADR-0067, AUTH-025), and each answer that holds a session says whether it must prove it (AUTH-026). A client then shows the code's screen, which names the address that the code goes to. The answer to a request for a code, `POST /v1/users/me/email/verification`, was the one place where a client read that address: the auth spec's Design chose it so that a client shows where to look without reading the account's record, which is refused until then. But that request sends a new code in place of the one before it, so a client that asked for the address undid the code that the person might be about to type, such as the one that their registration sent, read after the app was opened again. The desktop client found it as it built that screen, and the owner chose that the API change first (#108).

The alternatives were:

- **`GET /v1/users/me` served to an account that must prove its address,** through `Routes::verifying`. A route that verifying needs also passes the gate of a second factor that the deployment requires (AUTH-070), so the record would reach an account that owes one too: a change of what that gate guarantees, which no one decided. It would also serve the record, which holds more than the address, before the proof.
- **A route of its own, `GET /v1/users/me/email/verification`,** which answers the address without sending a code. It adds an operation, with refusals of its own, where a field of answers that a client already reads, at each sign-in and as it takes up a session at its start, gives the same.
- **The address in every answer that holds a session, whatever the account's state.** It puts personal data into each refresh's answer for as long as the session lasts, where a client needs it only while the proof is owed.

## Decision

Each answer that holds a session, as AUTH-026 lists them, carries `email_to_verify`: the account's address while `email_verification_required` is true, and `null` while it is false (AUTH-016, AUTH-026). Its value comes from the read of the account that the answer makes to say whether the proof is owed, or, for a registration, from the address that it registers, so it takes no read of its own, and with email off nothing is read. The account's record stays refused until the proof (AUTH-025).

The descriptions of the operations in the OpenAPI document say which of them send a code by themselves, a registration, with a password or through a provider that doesn't prove the address (AUTH-027, AUTH-075), and that a code works for 10 minutes (AUTH-030), so a client tells a code that is on its way from one that it has to ask for.

## Consequences

- A client shows the address on the code's screen from the answer that it holds, and asks for a code only when the person does, so a code that is on its way keeps working.
- A client that takes up a session at its start, whose account must prove its address, can't tell whether a code that an earlier registration sent still works: a sign-in to an account that exists sends none, so the client offers to send one.
- `email_to_verify` is null exactly when `email_verification_required` is false, so the two say one thing twice. The flag stays, since `/v1` only grows (API-18).
- While an account owes the proof, its address is in each answer that holds a session, all of which go to a client of the account alone.

## Status

Proposed.
