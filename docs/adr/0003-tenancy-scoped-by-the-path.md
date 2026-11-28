# ADR-0003: Tenancy scoped by the path, with no active workspace

## Context

Most of what a user does happens in one of the workspaces they belong to, so every such request has to say which, and every query has to keep to it. A query that finds a row by its ID alone reaches another workspace's row whenever an ID leaks or a client sends the wrong one.

The alternative was to name the workspace in a header, with an active workspace that the server stores for each user and a sign-in returns. It saves a client a request, but the header and the stored choice can disagree, every device of the user shares the one choice, and when the stored workspace goes, a user who still belongs to others signs in to none until something repairs it.

## Decision

- A workspace's resources live under `/v1/workspaces/{workspace_id}/`, and no header selects a workspace (API-02). Authorization checks the workspace that the path names (API-14).
- But for the reads that DATA-16 exempts, every query on workspace data filters by the workspace ID of the proof that the operation runs under, which a repository function takes as a parameter, and a row ID alone never addresses tenant data.
- The server stores no active or default workspace for a user. A client lists the caller's workspaces (WORKSPACES-003) and remembers which one it works in, as the workspaces spec's "No active workspace" says.

## Consequences

- A request names exactly what it acts on, and nothing on the server has to agree with the client about which workspace it works in.
- A user's devices can each work in a different workspace, and a member reads any workspace they belong to, within their permissions, without switching.
- A client that shows one workspace at a time keeps that choice itself.
- A query that leaves out its workspace's filter is the fault this design leaves open; ADR-0004 says what catches it.

## Status

Accepted.
