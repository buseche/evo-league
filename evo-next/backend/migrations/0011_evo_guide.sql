-- "Como jugar" guide: a single markdown document (id is always 1) plus the images it embeds.
-- Images live in the database like the logo (no extra volume); the application caps each at 2 MB.
CREATE TABLE IF NOT EXISTS evo_guide (
  id TINYINT NOT NULL,
  title VARCHAR(80) NOT NULL DEFAULT 'Como jugar',
  body_md MEDIUMTEXT NOT NULL,
  updated_at DATETIME NOT NULL,
  PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

INSERT IGNORE INTO evo_guide (id, title, body_md, updated_at) VALUES (1, 'Como jugar', '', UTC_TIMESTAMP());

CREATE TABLE IF NOT EXISTS evo_guide_images (
  id BIGINT NOT NULL AUTO_INCREMENT,
  mime VARCHAR(40) NOT NULL,
  data MEDIUMBLOB NOT NULL,
  etag CHAR(16) NOT NULL,
  created_at DATETIME NOT NULL,
  PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
