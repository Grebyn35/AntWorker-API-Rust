# ADR-0149: `files` keeps a workspace's picture as it keeps an avatar

## Context

A workspace shows a picture, as a user shows an avatar (ADR-0120). The picture could be a public file of the workspace, which a column of the workspace names, or an image of its own kind, kept as an avatar is.

As a file, the workspace's list, reads and deletions of files would have to leave it out, or any member who may delete files could delete it through the files' route, with no entry or event of the workspace's. And as a file, it could be of any type and of the files' size limit, while ADR-0095 has every upload be of a kind that its bytes prove, and every list of a user's workspaces downloads each one's picture, which is ADR-0121's reason for an avatar's limit.

## Decision

- `files` keeps each workspace's picture as it keeps an avatar: one at most, in a table of its own, `workspace_pictures`, with its bytes under `pictures/`, served publicly at `/v1/public/workspace-pictures/{picture_id}`, with a new ID for each image (FILES-027, the files spec's Workspace pictures).
- A picture is a PNG, JPEG, GIF or WebP image of at most 1 MiB, its kind found from its bytes alone, as an avatar's is (WORKSPACES-020).
- `workspaces` sets and removes it through `PUT` and `DELETE /v1/workspaces/{workspace_id}/picture`, under `workspace.update`, moves the workspace's `version` with it, records its entries in the workspace's log, and publishes `workspace.updated`, as a rename does (WORKSPACES-019, WORKSPACES-021), and a workspace carries `picture_url` (WORKSPACES-022).

## Consequences

- A picture has no name, no visibility but public, and no place in the workspace's list of files, and `files.delete` deletes no picture.
- Each change of the picture reaches the members as a rename does, through the workspace's log and its event.
- A new image gets a new ID, and with it a new link, under which no cache holds an older image.
- A client shrinks an image to at most 1 MiB before it sends it.
- The bytes of a replaced or removed picture stay in the bucket until FILES-011 deletes them.

## Status

Accepted.
