//! Voice cast and key crew from Wikidata, the free database behind Wikipedia (public domain, no key).
//! RAWG knows the crew but not the actors. Asked once when a game page is first opened, then again
//! after 30 days, because volunteers keep adding to it.

use std::{collections::HashMap, time::Duration};

use anyhow::Context;
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

pub const API: &str = "https://query.wikidata.org/sparql";

#[derive(Debug, Deserialize)]
struct Answer {
    results: Bindings,
}
#[derive(Debug, Deserialize)]
struct Bindings {
    bindings: Vec<HashMap<String, Cell>>,
}
#[derive(Debug, Deserialize)]
struct Cell {
    value: String,
}

/// Text inside a SPARQL "..." string.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Finds the game by its RAWG address, or by its exact English title and release year, then lists its people.
fn query(title: &str, rawg_slug: Option<&str>, year: Option<i32>) -> Option<String> {
    let mut ways = vec![];
    if let Some(slug) = rawg_slug {
        ways.push(format!("{{ ?game wdt:P9968 {} . }}", quoted(slug)));
    }
    if let Some(y) = year {
        // The year keeps remakes with the same name apart (Resident Evil 4, 2005 and 2023).
        ways.push(format!(
            "{{ ?game rdfs:label {}@en ; wdt:P31 wd:Q7889 ; wdt:P577 ?date . FILTER(YEAR(?date) = {y}) }}",
            quoted(title)
        ));
    }
    if ways.is_empty() {
        return None;
    }
    Some(format!(
        r#"SELECT DISTINCT ?job ?personLabel ?roleLabel ?roleName WHERE {{
  {{ SELECT DISTINCT ?game WHERE {{ {} }} LIMIT 1 }}
  VALUES (?has ?is ?job) {{
    (p:P725 ps:P725 "cast") (p:P161 ps:P161 "cast") (p:P57 ps:P57 "Director") (p:P287 ps:P287 "Designer")
    (p:P58 ps:P58 "Writer") (p:P86 ps:P86 "Composer") (p:P162 ps:P162 "Producer")
  }}
  ?game ?has ?st . ?st ?is ?person .
  OPTIONAL {{ ?st pq:P407 ?language }}
  FILTER(!BOUND(?language) || ?language = wd:Q1860)
  OPTIONAL {{ ?st pq:P453 ?role }}
  OPTIONAL {{ ?st pq:P4633 ?roleName }}
  SERVICE wikibase:label {{ bd:serviceParam wikibase:language "en,mul" . }}
}} LIMIT 300"#,
        ways.join(" UNION ")
    ))
}

/// Wikidata answers with the item's number ("Q123") when it has no name in English.
fn named(v: Option<&Cell>) -> Option<&str> {
    let v = v?.value.trim();
    let number = v.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    (!v.is_empty() && !number).then_some(v)
}

/// Asks at most once per game per month, whoever opens the page. After a failure, again in an hour.
pub async fn fill_cast(db: &PgPool, api: &str, game: Uuid) -> anyhow::Result<()> {
    let row: Option<(String, Option<String>, Option<i32>)> = sqlx::query_as(
        "UPDATE games SET cast_at = now() WHERE id = $1 AND (cast_at IS NULL OR cast_at < now() - interval '30 days')
         RETURNING title, rawg_slug, EXTRACT(YEAR FROM release_date)::int",
    )
    .bind(game)
    .fetch_optional(db)
    .await?;
    let Some((title, slug, year)) = row else { return Ok(()) };
    let Some(q) = query(&title, slug.as_deref(), year) else { return Ok(()) };
    match ask(api, &q).await {
        Ok(answer) => save(db, game, &answer).await,
        Err(e) => {
            sqlx::query("UPDATE games SET cast_at = now() - interval '30 days' + interval '1 hour' WHERE id = $1").bind(game).execute(db).await?;
            Err(e)
        }
    }
}

async fn ask(api: &str, q: &str) -> anyhow::Result<Answer> {
    // They ask every program to say who it is.
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Mains/0.1 (https://github.com/omarmousa96103/mains-unified-gaming-app)")
        .build()?;
    let res = http.get(api).query(&[("query", q), ("format", "json")]).send().await.context("couldn't reach Wikidata")?;
    res.error_for_status()?.json().await.context("unexpected answer from Wikidata")
}

async fn save(db: &PgPool, game: Uuid, answer: &Answer) -> anyhow::Result<()> {
    // One line per person: someone who voices three characters gets all three.
    let mut people: Vec<(&str, &str, Vec<&str>)> = vec![];
    for b in &answer.results.bindings {
        let (Some(job), Some(name)) = (b.get("job"), named(b.get("personLabel"))) else { continue };
        let (kind, role) = match job.value.as_str() {
            "cast" => ("cast", named(b.get("roleLabel")).or(named(b.get("roleName")))),
            job => ("crew", Some(job)),
        };
        match people.iter_mut().find(|p| p.0 == kind && p.1 == name) {
            Some(p) => {
                if let Some(r) = role.filter(|r| !p.2.contains(r)) {
                    p.2.push(r);
                }
            }
            None => people.push((kind, name, role.into_iter().collect())),
        }
    }
    // Known characters first.
    people.sort_by_key(|p| p.2.is_empty());
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM game_people WHERE game_id = $1 AND source = 'wikidata'").bind(game).execute(&mut *tx).await?;
    for (i, (kind, name, roles)) in people.iter().enumerate() {
        sqlx::query("INSERT INTO game_people (game_id, source, kind, name, role, position) VALUES ($1, 'wikidata', $2, $3, $4, $5) ON CONFLICT DO NOTHING")
            .bind(game)
            .bind(kind)
            .bind(name)
            .bind(roles.join(", "))
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cannot_break_out_of_the_question() {
        let q = query(r#"Evil" . } DROP \ "#, None, Some(2020)).unwrap();
        assert!(q.contains(r#""Evil\" . } DROP \\ "@en"#), "{q}");
        assert!(query("No year, no link", None, None).is_none());
    }
}
