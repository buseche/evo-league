-- Configurable formats. Existing rows keep their behaviour: final_format 'knockout', one leg,
-- no third-place match. `groups` keeps meaning phase 1 (a league when num_groups = 1).
ALTER TABLE evo_tournaments
  MODIFY status ENUM('draft','groups','final_league','knockout','finished') NOT NULL DEFAULT 'draft',
  ADD COLUMN final_format ENUM('none','knockout','league') NOT NULL DEFAULT 'knockout',
  ADD COLUMN knockout_legs TINYINT UNSIGNED NOT NULL DEFAULT 1,
  ADD COLUMN final_legs TINYINT UNSIGNED NOT NULL DEFAULT 1,
  ADD COLUMN final_league_legs TINYINT UNSIGNED NOT NULL DEFAULT 1,
  ADD COLUMN third_place TINYINT(1) NOT NULL DEFAULT 0;

-- A knockout tie is one (round, slot) with a row per leg; the tie winner lives on the last leg.
-- Group and final-league round-robin legs stay encoded in `round`, so their leg is always 1.
ALTER TABLE evo_tournament_matches
  MODIFY stage ENUM('group','knockout','final_league','third_place') NOT NULL,
  ADD COLUMN leg TINYINT UNSIGNED NOT NULL DEFAULT 1 AFTER `slot`,
  DROP INDEX uq_slot,
  ADD UNIQUE KEY uq_slot (tournament_id, stage, group_label, `round`, `slot`, leg);
