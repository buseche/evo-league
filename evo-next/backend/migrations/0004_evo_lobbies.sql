-- Lobbies of the game server. evo_lobbies is the desired list (edited from the admin panel);
-- Sixserver reads it at startup and falls back to sixserver.yaml when it is empty or missing.
-- evo_lobbies_active is written by Sixserver and records what is actually running.
CREATE TABLE IF NOT EXISTS evo_lobbies (
  id BIGINT AUTO_INCREMENT PRIMARY KEY,
  position INT NOT NULL,
  name VARCHAR(48) NOT NULL UNIQUE,
  lobby_type VARCHAR(40) NOT NULL DEFAULT 'open',
  show_matches TINYINT(1) NOT NULL DEFAULT 1,
  check_roster_hash TINYINT(1) NOT NULL DEFAULT 1,
  updated_at DATETIME NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS evo_lobbies_active (
  position INT PRIMARY KEY,
  name VARCHAR(48) NOT NULL,
  lobby_type VARCHAR(40) NOT NULL,
  show_matches TINYINT(1) NOT NULL,
  check_roster_hash TINYINT(1) NOT NULL,
  source VARCHAR(8) NOT NULL,
  started_at DATETIME NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
