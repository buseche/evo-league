-- player_id mirrors weblm_players.player_id (int(10) signed); no FK so legacy tables stay untouched.
CREATE TABLE IF NOT EXISTS evo_sessions (
  token_hash CHAR(64) NOT NULL,
  player_id INT NOT NULL,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  expires_at DATETIME NOT NULL,
  PRIMARY KEY (token_hash),
  KEY idx_expires (expires_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
