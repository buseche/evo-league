-- No FKs to legacy MyISAM tables: player_id mirrors weblm_players.player_id (signed int) and
-- six_match_id mirrors six_matches.id (bigint unsigned). Real FKs only among evo_ tables.
CREATE TABLE IF NOT EXISTS evo_tournaments (
  id BIGINT NOT NULL AUTO_INCREMENT,
  name VARCHAR(100) NOT NULL,
  status ENUM('draft','groups','knockout','finished') NOT NULL DEFAULT 'draft',
  num_groups TINYINT UNSIGNED NOT NULL,
  qualifiers_per_group TINYINT UNSIGNED NOT NULL,
  group_legs TINYINT UNSIGNED NOT NULL,
  patch_id BIGINT NULL,
  starts_at DATETIME NULL,
  created_by INT NOT NULL,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (id),
  KEY idx_status (status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS evo_tournament_entries (
  id BIGINT NOT NULL AUTO_INCREMENT,
  tournament_id BIGINT NOT NULL,
  player_id INT NOT NULL,
  team_index INT NULL,
  group_label CHAR(1) NULL,
  seed INT NULL,
  PRIMARY KEY (id),
  UNIQUE KEY uq_tournament_player (tournament_id, player_id),
  KEY idx_player (player_id),
  CONSTRAINT fk_entry_tournament FOREIGN KEY (tournament_id)
    REFERENCES evo_tournaments (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- group_label is '' (not NULL) for knockout rows: MySQL unique indexes treat NULLs as distinct,
-- which would let duplicate knockout slots through. The API maps '' to null.
CREATE TABLE IF NOT EXISTS evo_tournament_matches (
  id BIGINT NOT NULL AUTO_INCREMENT,
  tournament_id BIGINT NOT NULL,
  stage ENUM('group','knockout') NOT NULL,
  group_label CHAR(1) NOT NULL DEFAULT '',
  `round` INT NOT NULL,
  `slot` INT NOT NULL,
  home_entry_id BIGINT NULL,
  away_entry_id BIGINT NULL,
  home_score INT UNSIGNED NULL,
  away_score INT UNSIGNED NULL,
  winner_entry_id BIGINT NULL,
  status ENUM('pending','played') NOT NULL DEFAULT 'pending',
  source ENUM('auto','manual') NULL,
  six_match_id BIGINT UNSIGNED NULL,
  played_at DATETIME NULL,
  PRIMARY KEY (id),
  UNIQUE KEY uq_slot (tournament_id, stage, group_label, `round`, `slot`),
  UNIQUE KEY uq_six_match (six_match_id),
  KEY idx_status (status),
  CONSTRAINT fk_match_tournament FOREIGN KEY (tournament_id)
    REFERENCES evo_tournaments (id) ON DELETE CASCADE,
  CONSTRAINT fk_match_home FOREIGN KEY (home_entry_id)
    REFERENCES evo_tournament_entries (id) ON DELETE CASCADE,
  CONSTRAINT fk_match_away FOREIGN KEY (away_entry_id)
    REFERENCES evo_tournament_entries (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
