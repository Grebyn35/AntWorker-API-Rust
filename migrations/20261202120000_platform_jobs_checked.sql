-- Whether a job's enqueue took the proof that its email may be sent (SEC-13, ADR-0273):
-- UnitOfWork::enqueue_email writes true, and UnitOfWork::enqueue false. The dispatcher gives the
-- run of a job of a kind that Jobs::queued_email registered its proof only when the job's value is
-- true, and moves a job whose value is false to the dead-letter state at its first run, without
-- running its handler (PLATFORM-114).
--
-- An insert that names no value takes true, as a replica of a release before this column inserts
-- the jobs of its emails while a deploy runs both, and so do the rows that wait as it is added
-- (DATA-10).
ALTER TABLE jobs ADD COLUMN checked boolean NOT NULL DEFAULT true;
