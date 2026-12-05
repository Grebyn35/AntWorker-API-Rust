# ADR-0276: A change is told to the streams that may read it

## Context

A client reads its state over REST once its stream's `stream.opened` arrives, and then follows the stream, so that it shows a change without asking for it again ([realtime spec](../spec/realtime.md#design)). No rule said which changes publish an event: API-19 says how an event is named, and SEC-19 whom one reaches. Each module's behaviors named their events one by one, so a change that published none broke no statement, and a review had none to hold it against.

Four changes that a user makes through a route of their own had so stayed without an event: confirming the setup of an authenticator app, asking for new recovery codes, removing the app, and requesting an export. They change what `GET /v1/users/me/second-factors` or the list of the user's exports answers, but for new recovery codes of an account that still holds all ten, and the user's other devices showed the earlier state until they read it again, while a change of their sessions or of their identities reached them at once (AUTH-046, AUTH-089).
A fifth, declining an invitation, told the workspace's members and not the invitee's own other devices, which went on listing it. <!-- part: invitations -->
ADR-0275 had given another change that published none its events, by a decision of its own: an operator's change of who is a superadmin. <!-- part: superadmins -->

To see what the routes publish, a run of the integration tests read, for each successful request that wasn't safe, the audit entries that the request recorded and the events that it published. Of 3,574 such requests to the API's 56 routes that aren't safe, none published an event without recording an entry. Those that recorded an entry and published nothing held 13 actions: the four above, and nine of requests that the rule below lets publish nothing, such as a session's refresh.

One more change showed only once the rule below was read against what each `GET` answers, since its request published another event, its session's: a sign-in through a provider that proves its account's address changes the record that `GET /v1/users/me` answers, and its version, and with email off the account's other clients may hold a stream (AUTH-075).

The alternatives were:

- **No rule**, and an event for each change as someone misses it. The next change that publishes nothing would again break no statement.
- **A rule without exceptions**, by which every change publishes. A refresh, which a client sends each time its session's access token expires, would tell every device of its user of that session's new expiry; a time that passes is no unit of work's change, so nothing would publish that an export or a session has expired; and a deletion would publish for each row that goes with the one it deletes.
- **One event for the second factors**, whose payload says what they are. An event's name says what changed, as `session.ended` and `identity.removed` do (AUTH-046, AUTH-089), so a client tells a removal from a setup without a read, and each of the three changes has an audit action, whose name its event takes.
- **An event for the operator's removal of a second factor.** It ends every session of the user, so each of their streams closes, and a client that signs in again reads its state anew (AUTH-072).
- **An event for a use of a recovery code**, which changes `recovery_codes_left`. It is a use of a credential, as a check of the app's code is, which moves the app's `last_used_at`, and with email on the account's address gets an email of it (AUTH-068).
- For the invitee's event of a decline, **the decline's verb on a name of the invitee's resource**, `received_invitation.declined`, as the document names an invitation that its invitee reads. The invitee's three other events name that resource `invitation`, so the catalog would name one invitation two ways. <!-- part: invitations -->
- For the rule's check, **review alone**, which had let the changes above stay. **A list of the routes that publish nothing** names a whole route where one of its changes needs no event, as a sign-in's challenge does beside the session that another sign-in starts. **A declaration on each audit action, which the commit enforces**, fails a request in production where a test can fail, and asks a choice of every action, each failure's among them.

## Decision

API-21 says when a change publishes an event: a unit of work that creates, changes or deletes what a read, a `GET`, answers of a user's own resources, or of a workspace's, publishes an event of the change, a user event to that user's streams, or a workspace event. What the answer of the request that makes a change alone shows, such as a setup's secret, is nothing that a read answers. The rule lists the changes that need no event: one whose commit closes each stream that its event would reach, or whose account may open no stream yet; a use of a session or of another credential; what a time that the resource's answer gives ends; a change of an audit log; and what a change of one resource leaves different in another's answer.

Under the rule:

- Confirming a setup publishes the user event `second_factor.enabled`, asking for new recovery codes `recovery_codes.issued`, and removing one's app `second_factor.removed`, each with `{"user_id": <the user's ID>}` (AUTH-110). The operator's removal of an app and a use of a code publish none of them.
- Requesting an export publishes the user event `export.requested`, with `{"export_id": <its ID>}` (ACCOUNTS-020).
- A sign-in through a provider that proves its account's address publishes `user.updated` to the account's streams (AUTH-075). The confirmation of a code that proves an address publishes none, since no route serves its account a stream until then (AUTH-025).
- Declining an invitation publishes, beside the workspace event, the user event `invitation.turned_down` to the invitee's own streams, with the payload of `invitation.received` (INVITATIONS-017). The catalog keeps one frame type of each name, and the workspace event has `invitation.declined`, so the invitee's event takes a verb of its own, as `invitation.withdrawn` does beside `invitation.cancelled`. <!-- part: invitations -->
- API-19 says that two events that tell two audiences of one change, and whose names give one resource, take a verb each, and CODE-11 points to it.
- The tests' client checks the rule on each request that it sends: one that isn't safe, succeeds, and recorded an audit entry of an action outside `UNPUBLISHED`, the client's list of the actions that a request may record while it publishes none, fails its test when it published no event. The list holds the nine actions above, and `password.rehashed`, which a sign-in that answers a challenge may record, each with why a request that records it and publishes nothing needs no event. One of them, `email.verified`, the sign-in above records too, with its event: the list keeps the check from asking it of such a sign-in that answers a challenge, which a test of AUTH-075 asserts.

The owner decided on 2026-12-04 that these changes publish events, and that a rule says when a change does, and on 2026-12-05 the rule's statement, the changes that it lets publish nothing, and its check. The events' names and payloads were decided as the developer's choice within it.

## Consequences

- Each device of a user learns at once of a setup of their authenticator app, of its removal, of new recovery codes and of a requested export, as it learns of their sessions and their identities, and, with email off, that a provider proved their address.
- An invitee's other devices learn that they declined an invitation, which leaves their lists. <!-- part: invitations -->
- The events are additions to `/v1`, which a client that doesn't know them passes over (API-18).
- A request of a fork's module that isn't safe, succeeds, records an entry of an action outside the client's list and publishes no event fails the tests that send it, until its change publishes an event, or its action joins the list, with why it needs none ([guide](../guides/adding-a-module.md#what-the-checks-keep-about-the-product)).
- What the rule lets publish nothing stays as a client last read it until the client reads again, such as `recovery_codes_left` and an app's `last_used_at` after a use, and what an audit log holds.
- So does an invitee's list once the workspace of one of its invitations is deleted or renamed: accepting an invitation whose workspace is gone answers 404 (INVITATIONS-006). <!-- part: invitations -->
- The check reads the requests that the tests send, and whether one published at all. A change that a job or an operator's subcommand makes, and whom an event reaches, stay review's.
- An event for a change that the rule lets publish nothing is an addition that a later decision can make (API-18).

## Status

Accepted.
