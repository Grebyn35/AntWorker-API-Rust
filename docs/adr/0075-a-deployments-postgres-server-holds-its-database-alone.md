# ADR-0075: A deployment's Postgres server holds its database alone

## Context

`bootstrap` creates two database roles, `owner` and `app` (DATA-12), and roles belong to the whole Postgres server, so every database on a server shares them. Two deployments on one server, such as a staging and a production one on one managed Postgres, would each set the roles' passwords to their own, and each one's URLs would reach the other's tables.

The alternative was roles named after each deployment's URLs, so that deployments share a server. It saves a second small server, but the deployments would still share the server's connections, locks, disk and administrator: a staging mistake, such as a migration that holds locks or fills the disk, reaches production, and a leaked staging credential reaches the server that holds production's data. And the first migration's grants, the startup check of the role (PLATFORM-001) and `check-schema` would each follow a role's name per deployment.

## Decision

A deployment's Postgres server holds no other deployment's database, and `bootstrap`'s roles are named `owner` and `app` (DATA-12, [deploy.md](../operations/deploy.md#choosing-the-services)). In production, `bootstrap` refuses, before it changes a role, a server that holds another database that either role owns or holds a privilege on, and names that database (PLATFORM-003). A staging deployment runs the bundled Postgres on a server of its own instead.

## Consequences

- A migration that holds locks or fills the disk, or a leaked credential, of one deployment reaches no server that holds another deployment's data.
- The first migration's grants, the startup check of the role and `check-schema` name two fixed roles.
- Each deployment with a managed database needs a provider's server of its own.
- Outside production, `bootstrap` checks nothing of the kind: the tests keep their databases on one server, where they share the roles by design.

## Status

Accepted.
