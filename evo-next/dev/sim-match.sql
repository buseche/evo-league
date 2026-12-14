-- Finished 1v1 played now. Variables set by dev.sh: @a, @b (profile names), @sa, @sb (scores).
SET @pa = (SELECT id FROM six_profiles WHERE name = @a AND deleted = 0 LIMIT 1);
SET @pb = (SELECT id FROM six_profiles WHERE name = @b AND deleted = 0 LIMIT 1);
INSERT INTO six_matches (score_home, score_away, lobbyName, minutes, numParticipants, played_on)
VALUES (@sa, @sb, 'dev-sim', 10, 2, NOW());
SET @mid = LAST_INSERT_ID();
INSERT INTO six_matches_played (match_id, profile_id, home, pointsDiff, ratingDiff) VALUES
  (@mid, @pa, 1, 0, 0),
  (@mid, @pb, 0, 0, 0);
INSERT INTO six_matches_info (matchId, type, matchStart, duration, matchTime, timeLimit, numberOfPauses,
  conditionSetting, injuries, maxNoOfSubstitutions, matchTypeEx, matchTypePk, timeSetting, season, weather)
VALUES (@mid, 'F', NOW(), 600, 1, 0, 3, 2, 0, 6, 0, 0, 1, 1, 0);
SELECT @mid AS match_id;
