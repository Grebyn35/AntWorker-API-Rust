# ADR-0153: The API sets no limit on the workspaces a user creates

## Context

In the personal shape, each user works in one workspace, which nobody joins. The question was whether the API should hold a user to that one workspace. The API doesn't know its fork's shape: the parts that a fork keeps give it its shape (ADR-0039), and the capabilities tell a client those parts rather than a shape's name (ADR-0118).

One alternative was a refusal of a second workspace in the personal shape. It needs the API to know its shape, through a setting, and a client's handling of two devices that each create a workspace would stay the same work: a refusal to handle instead of a list to read again.
A fork removes parts so that it carries no code for a shape it doesn't use, and a removal only deletes lines, so it can't add the refusal. <!-- part: removal -->

The other was a deployment's cap on the workspaces a user owns. It needs no knowledge of the shape, and a personal fork would set it to 1, but no product asks for it yet, and a later release could add it, or a fork in its own creation of a workspace.

## Decision

- The API sets no limit on the workspaces a user creates, in the personal shape as in any other, and has no notion of a personal workspace.
- That a user of the personal shape has one workspace is the client's doing: it creates one whenever a signed-in user belongs to none, works in the oldest workspace the user belongs to, and lists the user's workspaces again after creating one, before working in any (architecture, "Workspace shapes").

## Consequences

- A workspace made outside the client changes nothing its user sees, since the client works in the oldest.
- In the personal shape nobody joins a workspace, so a second one reaches no other user's data, and it goes with its owner's account when they delete it (ACCOUNTS-013).
- Two devices that each found no workspace and each created one both work in the older, and the other stays empty.
- No setting of the API names a shape.

## Status

Accepted.
