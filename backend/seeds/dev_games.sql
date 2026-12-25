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

-- Sample details so pages look real before the IGDB import runs (IGDB overwrites these).
UPDATE games SET summary = d.summary, genres = d.genres, platform_names = d.platforms,
       critic_rating = d.critic, user_rating = d.users, user_rating_count = d.users_n,
       total_rating = (d.critic + d.users) / 2, total_rating_count = d.users_n
FROM (VALUES
  ('elden-ring', 'An open-world action RPG set in the Lands Between. Explore freely, fight brutal bosses and build your character your way.', ARRAY['Role-playing (RPG)', 'Adventure'], ARRAY['PC (Microsoft Windows)', 'PlayStation 4', 'PlayStation 5', 'Xbox One', 'Xbox Series X|S'], 95.0::real, 92.0::real, 2400),
  ('red-dead-redemption-2', 'Ride with Arthur Morgan and the Van der Linde gang across a dying American frontier in a sprawling open-world western.', ARRAY['Adventure', 'Shooter'], ARRAY['PC (Microsoft Windows)', 'PlayStation 4', 'Xbox One'], 97.0, 93.0, 3100),
  ('fortnite', 'A free-to-play battle royale where 100 players drop in, build, and fight to be the last one standing.', ARRAY['Shooter'], ARRAY['PC (Microsoft Windows)', 'PlayStation 5', 'Xbox Series X|S', 'Nintendo Switch', 'Android', 'iOS'], 81.0, 72.0, 1800),
  ('grand-theft-auto-vi', 'The next Grand Theft Auto, set in the state of Leonida.', ARRAY['Adventure', 'Shooter'], ARRAY['PlayStation 5', 'Xbox Series X|S'], NULL, NULL, 0),
  ('valorant', 'A 5v5 tactical shooter where precise gunplay meets unique agent abilities.', ARRAY['Shooter', 'Tactical'], ARRAY['PC (Microsoft Windows)', 'PlayStation 5', 'Xbox Series X|S'], 80.0, 74.0, 1200),
  ('apex-legends', 'A free-to-play hero battle royale with squads of three and fast, fluid movement.', ARRAY['Shooter'], ARRAY['PC (Microsoft Windows)', 'PlayStation 5', 'Xbox Series X|S', 'Nintendo Switch'], 88.0, 79.0, 1500),
  ('counter-strike-2', 'The next era of Counter-Strike: classic 5v5 bomb defusal rebuilt on a new engine.', ARRAY['Shooter', 'Tactical'], ARRAY['PC (Microsoft Windows)', 'Linux'], 82.0, 75.0, 900),
  ('mortal-kombat-1', 'A reborn Mortal Kombat universe with a new story, Kameo fighters and brutal fatalities.', ARRAY['Fighting'], ARRAY['PC (Microsoft Windows)', 'PlayStation 5', 'Xbox Series X|S', 'Nintendo Switch'], 84.0, 70.0, 600),
  ('minecraft', 'Build anything you can imagine, explore endless worlds and survive the night.', ARRAY['Simulator', 'Adventure'], ARRAY['PC (Microsoft Windows)', 'PlayStation 4', 'Xbox One', 'Nintendo Switch', 'Android', 'iOS'], 93.0, 85.0, 2900)
) AS d(slug, summary, genres, platforms, critic, users, users_n)
WHERE games.slug = d.slug;
