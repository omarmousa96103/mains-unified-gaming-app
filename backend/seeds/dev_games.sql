-- Sample games for local development. The real catalog will come from IGDB.
-- Run with: psql "$DATABASE_URL" -f backend/seeds/dev_games.sql
INSERT INTO games (title, slug, release_date) VALUES
  ('Elden Ring', 'elden-ring', '2022-02-25'),
  ('Red Dead Redemption 2', 'red-dead-redemption-2', '2018-10-26'),
  ('Fortnite', 'fortnite', '2017-07-21'),
  ('Grand Theft Auto VI', 'grand-theft-auto-vi', NULL),
  ('Valorant', 'valorant', '2020-06-02'),
  ('Apex Legends', 'apex-legends', '2019-02-04'),
  ('Counter-Strike 2', 'counter-strike-2', '2023-09-27'),
  ('Mortal Kombat 1', 'mortal-kombat-1', '2023-09-19'),
  ('Forza Horizon 5', 'forza-horizon-5', '2021-11-09'),
  ('Baldur''s Gate 3', 'baldurs-gate-3', '2023-08-03'),
  ('God of War Ragnarök', 'god-of-war-ragnarok', '2022-11-09'),
  ('Minecraft', 'minecraft', '2011-11-18')
ON CONFLICT (slug) DO NOTHING;

INSERT INTO game_platforms (game_id, platform)
SELECT g.id, p.platform
FROM games g
JOIN (VALUES
  ('elden-ring', 'psn'), ('elden-ring', 'xbox'), ('elden-ring', 'steam'),
  ('red-dead-redemption-2', 'psn'), ('red-dead-redemption-2', 'xbox'), ('red-dead-redemption-2', 'steam'),
  ('fortnite', 'psn'), ('fortnite', 'xbox'),
  ('grand-theft-auto-vi', 'psn'), ('grand-theft-auto-vi', 'xbox'),
  ('valorant', 'psn'), ('valorant', 'xbox'),
  ('apex-legends', 'psn'), ('apex-legends', 'xbox'), ('apex-legends', 'steam'),
  ('counter-strike-2', 'steam'),
  ('mortal-kombat-1', 'psn'), ('mortal-kombat-1', 'xbox'), ('mortal-kombat-1', 'steam'),
  ('forza-horizon-5', 'xbox'), ('forza-horizon-5', 'steam'), ('forza-horizon-5', 'psn'),
  ('baldurs-gate-3', 'steam'), ('baldurs-gate-3', 'psn'), ('baldurs-gate-3', 'xbox'),
  ('god-of-war-ragnarok', 'psn'), ('god-of-war-ragnarok', 'steam'),
  ('minecraft', 'psn'), ('minecraft', 'xbox')
) AS p(slug, platform) ON p.slug = g.slug
ON CONFLICT DO NOTHING;
