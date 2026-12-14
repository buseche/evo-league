-- Team emblems for the web UI, keyed by the game's own team index. The bytes live in the
-- database like the branding logo (no extra volume to deploy). Rows reference the patch, not
-- evo_patch_teams, because a re-import replaces the team rows and the emblems must survive it.
-- The image is the 700x700 PNG the source publishes (about 20-80 KB); the application caps it
-- at 2 MB, under the 4 MB default max_allowed_packet of MySQL 5.7.
CREATE TABLE IF NOT EXISTS evo_patch_emblems (
  patch_id BIGINT NOT NULL,
  team_index INT UNSIGNED NOT NULL,
  content_type VARCHAR(40) NOT NULL,
  image MEDIUMBLOB NOT NULL,
  etag CHAR(16) NOT NULL,
  source_url VARCHAR(300) NOT NULL,
  fetched_at DATETIME NOT NULL,
  PRIMARY KEY (patch_id, team_index),
  CONSTRAINT fk_patch_emblem_patch FOREIGN KEY (patch_id)
    REFERENCES evo_patches (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
