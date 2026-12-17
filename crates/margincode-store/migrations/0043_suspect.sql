-- A `suspect` verdict says a record reads as an attempt to instruct or misuse the agents that
-- read it. Unlike the other kinds it acts at once: the record is held for a person
-- (`records.held_reason`, migration 0040), within a cap per run. `holds` marks the suspect that
-- held its record, so retracting it (or undoing its run) takes that hold back and a run's holds
-- can be counted; no other verdict holds anything.
ALTER TABLE record_verdicts
    DROP CONSTRAINT record_verdicts_verdict_check,
    ADD CONSTRAINT record_verdicts_verdict_check CHECK (verdict IN
        ('confirmed', 'disputed', 'duplicate', 'outdated', 'promote', 'conflict', 'suspect',
         'retracted')),
    ADD COLUMN holds boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT record_verdicts_holds CHECK (NOT holds OR verdict = 'suspect');
CREATE INDEX record_verdicts_holds_dream ON record_verdicts (dream_id) WHERE holds;
