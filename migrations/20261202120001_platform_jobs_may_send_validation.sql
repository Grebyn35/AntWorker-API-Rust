-- Reads the jobs against the `NOT NULL` of may_send that the migration before this one added,
-- under a lock that lets a unit of work enqueue a job meanwhile (DATA-10).
ALTER TABLE jobs VALIDATE CONSTRAINT jobs_may_send_not_null;
