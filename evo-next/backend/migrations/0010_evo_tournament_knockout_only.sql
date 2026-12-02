-- Pure knockout tournaments: 0 skips phase 1 and the draw builds the bracket directly. The
-- phase 1 columns keep neutral values for those rows. Existing rows keep their group stage.
ALTER TABLE evo_tournaments
  ADD COLUMN group_stage TINYINT(1) NOT NULL DEFAULT 1;
