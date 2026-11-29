-- Each version of the deployment's terms of service that a user accepted (ACCOUNTS-033,
-- ADR-0267): the version, as TERMS_VERSION named it, and when they accepted it. A user accepts
-- each version once, and a row is never edited, so app may not update one (DATA-19). Deleting
-- the account deletes its rows too.
CREATE TABLE terms_acceptances (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id uuid NOT NULL,
    version text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT terms_acceptances_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    -- Its leading column also serves as the index of the foreign key (DATA-05).
    CONSTRAINT terms_acceptances_user_id_version_key UNIQUE (user_id, version)
);

REVOKE UPDATE ON terms_acceptances FROM app;
