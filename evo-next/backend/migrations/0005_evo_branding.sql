-- Site branding: a single row (id is always 1) holding the display name and an optional logo.
-- The logo lives in the database so deployments need no extra volume; the application caps it
-- at 1 MB, well under the 4 MB default max_allowed_packet of MySQL 5.7.
CREATE TABLE IF NOT EXISTS evo_branding (
  id TINYINT NOT NULL,
  site_name VARCHAR(40) NOT NULL DEFAULT 'evo-League',
  logo_mime VARCHAR(40) NULL,
  logo_data MEDIUMBLOB NULL,
  logo_etag CHAR(16) NULL,
  updated_at DATETIME NOT NULL,
  PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

INSERT IGNORE INTO evo_branding (id, site_name, updated_at) VALUES (1, 'evo-League', UTC_TIMESTAMP());
