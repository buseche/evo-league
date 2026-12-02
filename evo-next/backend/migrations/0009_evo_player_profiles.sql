-- Player profile extras that have no home in the legacy weblm_players row. Alias, nationality,
-- country and message stay in weblm_players so the legacy site keeps showing them.
-- fav_team_* hold patch team indexes (as in evo_tournament_entries.team_index). The avatar lives
-- in the database like the branding logo; the application caps it at 512 KB, well under the
-- 4 MB default max_allowed_packet of MySQL 5.7. player_id mirrors weblm_players.player_id (MyISAM,
-- so no FK).
CREATE TABLE IF NOT EXISTS evo_player_profiles (
  player_id INT NOT NULL,
  fav_team_1 INT UNSIGNED NULL,
  fav_team_2 INT UNSIGNED NULL,
  avatar_mime VARCHAR(40) NULL,
  avatar_data MEDIUMBLOB NULL,
  avatar_etag CHAR(16) NULL,
  updated_at DATETIME NOT NULL,
  PRIMARY KEY (player_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
