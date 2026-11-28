-- Who may download a file: those who may read it, or anyone (FILES-020).
CREATE TYPE file_visibility AS ENUM ('private', 'public');

-- The files of each workspace (the files spec): what the API knows of each, whose bytes are the
-- object its object_key names in the bucket. Rows are never updated, so the table has neither
-- updated_at nor version (DATA-02), and app may only insert, read and delete them.
CREATE TABLE workspace_files (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    workspace_id uuid NOT NULL,
    name text NOT NULL,
    media_type text NOT NULL,
    size_bytes bigint NOT NULL,
    -- The CRC-32 of its bytes, which an export's archive gives (FILES-025).
    crc32 bigint NOT NULL,
    visibility file_visibility NOT NULL,
    object_key text NOT NULL,
    uploader_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT workspace_files_object_key_key UNIQUE (object_key),
    CONSTRAINT workspace_files_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES workspaces (id) ON DELETE CASCADE,
    -- A file outlives the account of the member who uploaded it (ACCOUNTS-014).
    CONSTRAINT workspace_files_uploader_id_fkey FOREIGN KEY (uploader_id) REFERENCES users (id) ON DELETE SET NULL
);

-- A workspace's files, the latest uploaded first (FILES-007), which also indexes the foreign key
-- (DATA-05).
CREATE INDEX workspace_files_workspace_id_created_at_id_idx ON workspace_files (workspace_id, created_at DESC, id DESC);
CREATE INDEX workspace_files_uploader_id_idx ON workspace_files (uploader_id);

-- A name is text a user writes (DATA-23).
COMMENT ON COLUMN workspace_files.name IS 'personal_data';

REVOKE UPDATE ON workspace_files FROM app;

-- Each user's own files (FILES-016), as workspace_files holds a workspace's. Deleting the user
-- deletes their files' rows, since they belong to the account.
CREATE TABLE user_files (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id uuid NOT NULL,
    name text NOT NULL,
    media_type text NOT NULL,
    size_bytes bigint NOT NULL,
    crc32 bigint NOT NULL,
    visibility file_visibility NOT NULL,
    object_key text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT user_files_object_key_key UNIQUE (object_key),
    CONSTRAINT user_files_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

-- A user's files, the latest uploaded first (FILES-017), which also indexes the foreign key
-- (DATA-05).
CREATE INDEX user_files_user_id_created_at_id_idx ON user_files (user_id, created_at DESC, id DESC);

-- A name is text a user writes (DATA-23).
COMMENT ON COLUMN user_files.name IS 'personal_data';

REVOKE UPDATE ON user_files FROM app;

-- Each user's avatar, at most one (ADR-0120): an image as user_files holds a file, with no name, and
-- public. Setting a new one deletes the old row and inserts a new one, whose ID names its bytes,
-- so rows are never updated. Deleting the user deletes their avatar's row.
CREATE TABLE avatars (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id uuid NOT NULL,
    media_type text NOT NULL,
    size_bytes bigint NOT NULL,
    crc32 bigint NOT NULL,
    object_key text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT avatars_user_id_key UNIQUE (user_id),
    CONSTRAINT avatars_object_key_key UNIQUE (object_key),
    CONSTRAINT avatars_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

REVOKE UPDATE ON avatars FROM app;

-- Each workspace's picture, at most one (ADR-0149): an image as avatars holds a user's, with no name,
-- and public. Setting a new one deletes the old row and inserts a new one, whose ID names its
-- bytes, so rows are never updated. Deleting the workspace deletes its picture's row.
CREATE TABLE workspace_pictures (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    workspace_id uuid NOT NULL,
    media_type text NOT NULL,
    size_bytes bigint NOT NULL,
    crc32 bigint NOT NULL,
    object_key text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT workspace_pictures_workspace_id_key UNIQUE (workspace_id),
    CONSTRAINT workspace_pictures_object_key_key UNIQUE (object_key),
    CONSTRAINT workspace_pictures_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES workspaces (id) ON DELETE CASCADE
);

REVOKE UPDATE ON workspace_pictures FROM app;

-- The objects in the bucket that no row names, each with when its bytes may go
-- (FILES-011). A row is inserted, read and deleted, never updated.
CREATE TABLE object_deletions (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    object_key text NOT NULL,
    deletable_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT object_deletions_object_key_key UNIQUE (object_key)
);

-- The objects whose time has passed, for the deletion (FILES-011).
CREATE INDEX object_deletions_deletable_at_idx ON object_deletions (deletable_at);

REVOKE UPDATE ON object_deletions FROM app;
