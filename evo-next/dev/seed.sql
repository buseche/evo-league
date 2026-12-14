-- Dev seed (idempotent): admin flag, one six_profile per dev player, historical matches.
-- Marker for historical matches: six_matches.lobbyName = 'dev-seed'.
-- Players are registered through the real API first (see dev.sh seed), so ids come from weblm_players.

INSERT INTO weblm_admin (player_id, admin_full)
SELECT p.player_id, 'yes' FROM weblm_players p
WHERE p.name = 'devadmin'
  AND NOT EXISTS (SELECT 1 FROM weblm_admin a WHERE a.player_id = p.player_id);

-- name, rating, points, rank, disconnects, seconds_played
DROP TEMPORARY TABLE IF EXISTS dev_profiles;
CREATE TEMPORARY TABLE dev_profiles (
  name VARCHAR(32) NOT NULL, rating INT, points INT, `rank` INT, disconnects INT, seconds_played BIGINT
);
INSERT INTO dev_profiles VALUES
  ('cr7',         1620, 240, 1, 1, 36000),
  ('messi',       1610, 235, 2, 0, 39000),
  ('ronaldinho',  1560, 190, 3, 2, 28800),
  ('zidane',      1540, 180, 4, 0, 30600),
  ('maradona',    1520, 170, 5, 3, 25200),
  ('pele',        1500, 160, 6, 1, 27000),
  ('cruyff',      1480, 150, 7, 0, 23400),
  ('xavi',        1470, 140, 8, 1, 21600);

INSERT INTO six_profiles (user_id, name, ordinal, deleted, rating, points, `rank`, disconnects, seconds_played)
SELECT p.player_id, d.name, 0, 0, d.rating, d.points, d.`rank`, d.disconnects, d.seconds_played
FROM dev_profiles d
JOIN weblm_players p ON p.name = d.name
WHERE NOT EXISTS (SELECT 1 FROM six_profiles sp WHERE sp.user_id = p.player_id);

DROP PROCEDURE IF EXISTS dev_seed_match;
DROP PROCEDURE IF EXISTS dev_seed_all;

DELIMITER //

-- h1/h2 = home side, a1/a2 = away side ('' = empty slot). numParticipants = players on both sides.
CREATE PROCEDURE dev_seed_match(
  IN h1 VARCHAR(32), IN h2 VARCHAR(32), IN a1 VARCHAR(32), IN a2 VARCHAR(32),
  IN sh INT, IN sa INT, IN days_ago INT)
BEGIN
  DECLARE n INT;
  DECLARE dp INT;
  SET n = (h1 <> '') + (h2 <> '') + (a1 <> '') + (a2 <> '');
  SET dp = IF(sh > sa, 10, IF(sh < sa, -10, 0));
  INSERT INTO six_matches (score_home, score_away, lobbyName, minutes, numParticipants, played_on)
  VALUES (sh, sa, 'dev-seed', 10, n, DATE_SUB(NOW(), INTERVAL days_ago DAY));
  SET @dev_mid = LAST_INSERT_ID();
  INSERT INTO six_matches_played (match_id, profile_id, home, pointsDiff, ratingDiff)
  SELECT @dev_mid, sp.id, 1, dp, dp FROM six_profiles sp WHERE sp.name IN (h1, h2) AND sp.name <> '';
  INSERT INTO six_matches_played (match_id, profile_id, home, pointsDiff, ratingDiff)
  SELECT @dev_mid, sp.id, 0, -dp, -dp FROM six_profiles sp WHERE sp.name IN (a1, a2) AND sp.name <> '';
  -- Oldest match has no info row, to exercise the UI without settings.
  IF days_ago < 21 THEN
    INSERT INTO six_matches_info (matchId, type, matchStart, duration, matchTime, timeLimit, numberOfPauses,
      conditionSetting, injuries, maxNoOfSubstitutions, matchTypeEx, matchTypePk, timeSetting, season, weather)
    VALUES (@dev_mid, 'F', DATE_SUB(NOW(), INTERVAL days_ago DAY), 300 + 60 * MOD(@dev_mid, 5), MOD(@dev_mid, 6), 0, 3, 2, 0, 6, 0, 0, 1, 1, 0);
  END IF;
END//

CREATE PROCEDURE dev_seed_all()
BEGIN
  IF (SELECT COUNT(*) FROM six_matches WHERE lobbyName = 'dev-seed') = 0 THEN
    CALL dev_seed_match('cr7', '', 'messi', '', 2, 1, 21);
    CALL dev_seed_match('messi', '', 'cr7', '', 3, 3, 20);
    CALL dev_seed_match('ronaldinho', '', 'zidane', '', 1, 0, 19);
    CALL dev_seed_match('maradona', '', 'pele', '', 2, 2, 17);
    CALL dev_seed_match('xavi', '', 'cruyff', '', 0, 1, 16);
    CALL dev_seed_match('cr7', '', 'zidane', '', 4, 2, 14);
    CALL dev_seed_match('messi', '', 'xavi', '', 3, 0, 12);
    CALL dev_seed_match('pele', '', 'ronaldinho', '', 1, 2, 10);
    CALL dev_seed_match('cruyff', '', 'maradona', '', 2, 1, 8);
    CALL dev_seed_match('zidane', '', 'messi', '', 0, 2, 6);
    CALL dev_seed_match('cr7', 'xavi', 'messi', 'pele', 3, 2, 4);
    CALL dev_seed_match('ronaldinho', 'cruyff', 'zidane', 'maradona', 1, 1, 2);
  END IF;
END//

DELIMITER ;

CALL dev_seed_all();
DROP PROCEDURE dev_seed_all;
DROP PROCEDURE dev_seed_match;
DROP TEMPORARY TABLE dev_profiles;
