-- W3-04: a superseded approval keeps its row (EXPIRED) while a replacement
-- PENDING approval is inserted for the same run. Replace the original
-- one-approval-per-run constraint with "at most one PENDING per run".
ALTER TABLE approvals DROP CONSTRAINT IF EXISTS approvals_run_id_key;

CREATE UNIQUE INDEX IF NOT EXISTS approvals_one_pending_per_run
  ON approvals (run_id)
  WHERE status = 'PENDING';
