-- GitPulse 2.0 Phase 3 (v0.4.0): Custom repository display names (aliases) & visual Git enhancements

ALTER TABLE repositories ADD COLUMN custom_name TEXT;
