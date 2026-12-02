-- A job's may_send: UnitOfWork::enqueue_email, which takes a Checked, the proof that an email may
-- be sent, writes true, and UnitOfWork::enqueue, which takes none, false. The dispatcher reads it
-- for a job of a kind that Jobs::queued_email registered (PLATFORM-114, ADR-0273). A replica of
-- the previous release, which a deploy runs beside this one, names no value, and the jobs of its
-- emails take true, as the rows that wait as the column is added do (DATA-10).
ALTER TABLE jobs ADD COLUMN may_send boolean DEFAULT true;

-- The `NOT NULL` below holds for each row written from here on, and the next migration reads the
-- rows against it, so that neither migration reads the table's rows under a lock that keeps its
-- writes waiting (DATA-10).
ALTER TABLE jobs ADD CONSTRAINT jobs_may_send_not_null NOT NULL may_send NOT VALID;
