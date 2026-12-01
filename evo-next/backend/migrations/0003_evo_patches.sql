-- Imported game patches (teams and players read from an option file, CSV or JSON). Indexes are
-- the game's own team/player numbers, so (patch_id, *_index) is the natural key.
CREATE TABLE IF NOT EXISTS evo_patches (
  id BIGINT NOT NULL AUTO_INCREMENT,
  name VARCHAR(100) NOT NULL,
  six_patch_hash CHAR(32) NULL,
  imported_at DATETIME NOT NULL,
  PRIMARY KEY (id),
  UNIQUE KEY uq_patch_name (name)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS evo_patch_teams (
  patch_id BIGINT NOT NULL,
  team_index INT UNSIGNED NOT NULL,
  name VARCHAR(96) NOT NULL,
  abbr VARCHAR(16) NOT NULL,
  kind ENUM('club','national') NOT NULL,
  -- Set when an admin renames the team; a re-import keeps the name/abbr of renamed rows.
  renamed TINYINT(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (patch_id, team_index),
  CONSTRAINT fk_patch_team_patch FOREIGN KEY (patch_id)
    REFERENCES evo_patches (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS evo_patch_players (
  patch_id BIGINT NOT NULL,
  player_index INT UNSIGNED NOT NULL,
  name VARCHAR(96) NOT NULL,
  shirt_name VARCHAR(32) NOT NULL,
  team_index INT UNSIGNED NULL,
  PRIMARY KEY (patch_id, player_index),
  KEY idx_patch_team (patch_id, team_index),
  CONSTRAINT fk_patch_player_patch FOREIGN KEY (patch_id)
    REFERENCES evo_patches (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- patch_id was created before evo_patches existed and no code could set it, so any value is
-- stale; clearing it lets the FK apply on a database that already holds tournaments.
UPDATE evo_tournaments SET patch_id = NULL WHERE patch_id IS NOT NULL;

ALTER TABLE evo_tournaments
  ADD CONSTRAINT fk_tournament_patch FOREIGN KEY (patch_id)
    REFERENCES evo_patches (id) ON DELETE RESTRICT;
