-- Single-row marker: its presence means the first-run wizard is finished (or was never needed).
CREATE TABLE IF NOT EXISTS evo_setup (
  id TINYINT NOT NULL PRIMARY KEY,
  completed_at DATETIME NOT NULL,
  completed_by INT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
