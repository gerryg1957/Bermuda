-- Shared by the My Games query and the removal transaction. Only consider
-- canonical games with exactly two occurrences, one from each known route.
WITH occurrences AS (
    SELECT s.id, s.game_id, s.source_id, s.original_path, src.name, src.version,
           count(*) OVER (PARTITION BY s.game_id) AS copies
    FROM game_sources s JOIN sources src ON src.id = s.source_id
), pairs AS (
    SELECT local.id AS local_id, remote.id AS remote_id
    FROM occurrences local
    JOIN occurrences remote ON remote.game_id = local.game_id
    JOIN game_metadata a ON a.game_source_id = local.id
    JOIN game_metadata b ON b.game_source_id = remote.id
    WHERE local.copies = 2
      AND local.name = 'Imported personal games' AND local.version = '1'
      AND remote.name = 'OGS' AND remote.version = '1'
      AND trim(a.black_player) <> '' AND a.black_player = b.black_player
      AND trim(a.white_player) <> '' AND a.white_player = b.white_player
      AND a.black_player <> a.white_player
      AND a.played_date = b.played_date AND date(a.played_date, '+0 days') = a.played_date
      AND (a.black_player_id IS NULL OR b.black_player_id IS NULL OR a.black_player_id = b.black_player_id)
      AND (a.white_player_id IS NULL OR b.white_player_id IS NULL OR a.white_player_id = b.white_player_id)
      AND (a.black_player_id IS NULL OR a.black_player_id IS NOT b.white_player_id)
      AND (a.white_player_id IS NULL OR a.white_player_id IS NOT b.black_player_id)
      AND (a.komi IS NULL OR b.komi IS NULL OR a.komi = b.komi)
      AND (a.handicap IS NULL OR b.handicap IS NULL OR a.handicap = b.handicap)
      AND (nullif(trim(a.result),'') IS NULL OR nullif(trim(b.result),'') IS NULL OR trim(a.result) = trim(b.result) COLLATE NOCASE)
      AND (nullif(trim(a.event),'') IS NULL OR nullif(trim(b.event),'') IS NULL OR a.event = b.event)
      AND (nullif(trim(a.black_rank),'') IS NULL OR nullif(trim(b.black_rank),'') IS NULL OR a.black_rank = b.black_rank)
      AND (nullif(trim(a.white_rank),'') IS NULL OR nullif(trim(b.white_rank),'') IS NULL OR a.white_rank = b.white_rank)
), entries AS (
    SELECT s.id, s.game_id, p.remote_id,
           -- Row IDs can be reused. Bind confirmation to the history and locators too.
           json_array(hex(g.canonical_hash), s.source_id, s.original_path,
                      r.id, r.source_id, r.original_path) AS removal_key,
           a.black_player, a.white_player, a.played_date, a.played_date_sort,
           coalesce(a.black_player_id, b.black_player_id) AS black_player_id,
           coalesce(a.white_player_id, b.white_player_id) AS white_player_id,
           coalesce(a.komi, b.komi) AS komi,
           CASE WHEN trim(a.result) <> '' OR r.id IS NULL THEN a.result ELSE b.result END AS result,
           CASE WHEN trim(a.event) <> '' OR r.id IS NULL THEN a.event ELSE b.event END AS event,
           CASE WHEN trim(a.black_rank) <> '' OR r.id IS NULL THEN a.black_rank ELSE b.black_rank END AS black_rank,
           CASE WHEN trim(a.white_rank) <> '' OR r.id IS NULL THEN a.white_rank ELSE b.white_rank END AS white_rank
    FROM occurrences s
    JOIN games g ON g.id = s.game_id
    LEFT JOIN pairs p ON p.local_id = s.id
    LEFT JOIN game_sources r ON r.id = p.remote_id
    LEFT JOIN game_metadata a ON a.game_source_id = s.id
    LEFT JOIN game_metadata b ON b.game_source_id = r.id
    WHERE s.id NOT IN (SELECT remote_id FROM pairs)
)
