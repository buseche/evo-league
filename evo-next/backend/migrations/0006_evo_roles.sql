-- Role assignments and the audit trail. Roles themselves are defined in code (auth::roles);
-- the legacy weblm_admin flags stay read-only and are merged at request time.
CREATE TABLE IF NOT EXISTS evo_user_roles (
  player_id INT NOT NULL,
  role VARCHAR(20) NOT NULL,
  granted_by INT NULL,
  granted_at DATETIME NOT NULL,
  PRIMARY KEY (player_id, role)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS evo_audit_log (
  id BIGINT AUTO_INCREMENT PRIMARY KEY,
  actor_id INT NULL,
  action VARCHAR(40) NOT NULL,
  target_player_id INT NULL,
  details VARCHAR(500) NULL,
  created_at DATETIME NOT NULL,
  KEY idx_created (created_at),
  KEY idx_target (target_player_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
