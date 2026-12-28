use std::collections::HashMap;

use crate::sqlx::{PgPool, Row};

use crate::error::{AppError, AppResult};
use crate::services::{cards, pokeapi};
use crate::types::{PokemonAbility, PokemonDetail, PokemonListing, PokemonMove, PokemonStat, PokemonSummary};

const FEATURED: [i64; 8] = [25, 6, 150, 133, 94, 448, 445, 149];

pub async fn listing(pool: &PgPool, query: &str, page: u32, per_page: u32) -> AppResult<PokemonListing> {
    let needle = query.trim().to_lowercase();
    let page = page.max(1);
    let per_page = per_page.max(1);
    let pattern = format!("%{needle}%");

    let total: i64 = if needle.is_empty() {
        crate::sqlx::query_scalar("SELECT count(*) FROM pokemon")
            .fetch_one(pool)
            .await?
    } else {
        crate::sqlx::query_scalar("SELECT count(*) FROM pokemon WHERE name ILIKE $1")
            .bind(&pattern)
            .fetch_one(pool)
            .await?
    };

    let offset = i64::from(page - 1) * i64::from(per_page);
    let rows = if needle.is_empty() {
        crate::sqlx::query("SELECT id, name, image FROM pokemon ORDER BY id LIMIT $1 OFFSET $2")
            .bind(i64::from(per_page))
            .bind(offset)
            .fetch_all(pool)
            .await?
    } else {
        crate::sqlx::query("SELECT id, name, image FROM pokemon WHERE name ILIKE $1 ORDER BY id LIMIT $2 OFFSET $3")
            .bind(&pattern)
            .bind(i64::from(per_page))
            .bind(offset)
            .fetch_all(pool)
            .await?
    };

    let rows: Vec<(i64, String, String)> = rows
        .into_iter()
        .map(|row| (row.get("id"), row.get("name"), row.get("image")))
        .collect();
    let items = summaries(pool, rows).await?;
    let total = total as u32;
    let total_pages = total.div_ceil(per_page).max(1);
    Ok(PokemonListing {
        items,
        page,
        per_page,
        total,
        total_pages,
        has_previous: page > 1,
        has_next: page < total_pages,
    })
}

pub async fn find(pool: &PgPool, key: &str) -> AppResult<Option<PokemonDetail>> {
    let mut result = summary(pool, key).await?;
    if let Some(mon) = &mut result {
        let data = crate::sqlx::query(
            "SELECT data->'go'->$1 AS profile, data->'moves' AS moves FROM dex_supplements WHERE source='pogo'",
        )
        .bind(mon.id.to_string())
        .fetch_optional(pool)
        .await?;
        let mut moves = HashMap::<String, PokemonMove>::new();
        if let Some(row) = data {
            moves = row.get::<crate::sqlx::types::Json<_>, _>("moves").0;
            mon.go = row
                .get::<Option<crate::sqlx::types::Json<_>>, _>("profile")
                .map(|v| v.0);
        }
        mon.moves = pokeapi::fetch_moves(&mon.name)
            .await
            .into_iter()
            .map(|item| {
                let mut details = moves.remove(&item.name).unwrap_or_default();
                details.name = item.name;
                details.level = item.level;
                details.method = item.method;
                details
            })
            .collect();
    }
    Ok(result)
}

pub async fn summary(pool: &PgPool, key: &str) -> AppResult<Option<PokemonDetail>> {
    let key = key.trim();
    let row = if let Ok(id) = key.parse::<i64>() {
        crate::sqlx::query(
            "SELECT id, name, image, shiny_image, height_m, weight_kg, base_experience FROM pokemon WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
    } else {
        crate::sqlx::query(
            "SELECT id, name, image, shiny_image, height_m, weight_kg, base_experience FROM pokemon WHERE name = $1",
        )
        .bind(key.to_lowercase())
        .fetch_optional(pool)
        .await?
    };
    let Some(row) = row else {
        return Ok(None);
    };
    let id: i64 = row.get("id");
    let name: String = row.get("name");
    let types = types_for(pool, &[id]).await?;
    let species = crate::sqlx::query("SELECT genus, flavor_text FROM pokemon_species WHERE pokemon_id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;

    Ok(Some(PokemonDetail {
        id: id as u32,
        name,
        image: row.get("image"),
        shiny_image: row.get("shiny_image"),
        types: types.get(&id).cloned().unwrap_or_default(),
        abilities: abilities_for(pool, id).await?,
        stats: stats_for(pool, id).await?,
        moves: Vec::new(),
        go: None,
        height_m: row.get("height_m"),
        weight_kg: row.get("weight_kg"),
        base_experience: row.get::<Option<i32>, _>("base_experience").map(|value| value as u32),
        genus: species.as_ref().and_then(|row| row.get("genus")),
        flavor_text: species.as_ref().and_then(|row| row.get("flavor_text")),
    }))
}

async fn summaries(pool: &PgPool, rows: Vec<(i64, String, String)>) -> AppResult<Vec<PokemonSummary>> {
    let ids: Vec<i64> = rows.iter().map(|(id, _, _)| *id).collect();
    let names: Vec<String> = rows.iter().map(|(_, name, _)| name.clone()).collect();
    let types = types_for(pool, &ids).await?;
    let previews = cards::previews_for_names(pool, &names).await.unwrap_or_default();
    Ok(rows
        .into_iter()
        .map(|(id, name, image)| {
            let card = previews.get(&name.trim().to_lowercase()).cloned();
            PokemonSummary {
                id: id as u32,
                name,
                image,
                types: types.get(&id).cloned().unwrap_or_default(),
                card,
            }
        })
        .collect())
}

async fn types_for(pool: &PgPool, ids: &[i64]) -> AppResult<HashMap<i64, Vec<String>>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = crate::sqlx::query(
        "SELECT pt.pokemon_id, t.name
         FROM pokemon_types pt JOIN types t ON t.id = pt.type_id
         WHERE pt.pokemon_id = ANY($1)
         ORDER BY pt.pokemon_id, pt.slot",
    )
    .bind(ids)
    .fetch_all(pool)
    .await?;
    let mut by_pokemon: HashMap<i64, Vec<String>> = HashMap::new();
    for row in rows {
        by_pokemon
            .entry(row.get("pokemon_id"))
            .or_default()
            .push(row.get("name"));
    }
    Ok(by_pokemon)
}

async fn abilities_for(pool: &PgPool, pokemon_id: i64) -> AppResult<Vec<PokemonAbility>> {
    let rows = crate::sqlx::query(
        "SELECT a.name, pa.is_hidden
         FROM pokemon_abilities pa JOIN abilities a ON a.id = pa.ability_id
         WHERE pa.pokemon_id = $1
         ORDER BY pa.slot",
    )
    .bind(pokemon_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| PokemonAbility {
            name: row.get("name"),
            is_hidden: row.get("is_hidden"),
        })
        .collect())
}

async fn stats_for(pool: &PgPool, pokemon_id: i64) -> AppResult<Vec<PokemonStat>> {
    let rows = crate::sqlx::query(
        "SELECT s.name, ps.value
         FROM pokemon_stats ps JOIN stats s ON s.id = ps.stat_id
         WHERE ps.pokemon_id = $1
         ORDER BY ps.sort_order",
    )
    .bind(pokemon_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| PokemonStat {
            name: row.get("name"),
            value: row.get::<i32, _>("value") as u32,
        })
        .collect())
}

pub async fn featured(pool: &PgPool) -> AppResult<Vec<PokemonSummary>> {
    let rows = crate::sqlx::query("SELECT id, name, image FROM pokemon WHERE id = ANY($1)")
        .bind(&FEATURED[..])
        .fetch_all(pool)
        .await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<(i64, String, String)> = rows
        .into_iter()
        .map(|row| (row.get("id"), row.get("name"), row.get("image")))
        .collect();
    let mut summaries = summaries(pool, rows).await?;
    let mut by_id: HashMap<u32, PokemonSummary> = summaries.drain(..).map(|summary| (summary.id, summary)).collect();
    Ok(FEATURED.iter().filter_map(|id| by_id.remove(&(*id as u32))).collect())
}

pub fn ensure_exists_name(name: &str) -> AppError {
    AppError::field("species", format!("O Pokémon `{name}` não existe na Pokédex."))
}

pub async fn refresh_supplements(pool: &PgPool) -> AppResult<()> {
    use crate::services::http::{get_json, get_text};
    use serde_json::{Value, json};
    let current: bool = crate::sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM dex_supplements WHERE source='pogo' AND refreshed_at>now()-interval '24 hours')",
    )
    .fetch_one(pool)
    .await?;
    if current {
        return Ok(());
    }
    let stats: Vec<Value> = get_json("https://pogoapi.net/api/v1/pokemon_stats.json").await?;
    let fast: Vec<Value> = get_json("https://pogoapi.net/api/v1/current_pokemon_moves.json").await?;
    let csv = get_text(
        "https://raw.githubusercontent.com/PokeAPI/pokeapi/master/data/v2/csv/moves.csv",
        None,
    )
    .await?;
    let mut base = HashMap::new();
    for row in stats.into_iter().filter(|v| v["form"] == "Normal") {
        if let Some(id) = row["pokemon_id"].as_u64() {
            base.insert(id, row);
        }
    }
    let mut profiles = HashMap::new();
    for row in fast.into_iter().filter(|v| v["form"] == "Normal") {
        let Some(id) = row["pokemon_id"].as_u64() else { continue };
        let Some(stat) = base.get(&id) else { continue };
        let profile = json!({"base_attack":stat["base_attack"],"base_defense":stat["base_defense"],"base_stamina":stat["base_stamina"],
            "fast_moves":row["fast_moves"],"charged_moves":row["charged_moves"],"updated":chrono::Utc::now().date_naive().to_string()});
        if let Ok(p) = serde_json::from_value::<crate::types::GoProfile>(profile) {
            profiles.insert(id.to_string(), p);
        }
    }
    let mut moves = HashMap::new();
    let kinds = [
        "", "normal", "fighting", "flying", "poison", "ground", "rock", "bug", "ghost", "steel", "fire", "water",
        "grass", "electric", "psychic", "ice", "dragon", "dark", "fairy",
    ];
    for line in csv.lines().skip(1) {
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() < 10 {
            continue;
        }
        let Some(kind) = fields[3].parse::<usize>().ok().and_then(|i| kinds.get(i)) else {
            continue;
        };
        let category = match fields[9] {
            "2" => "Físico",
            "3" => "Especial",
            _ => "Status",
        };
        moves.insert(
            fields[1].replace('-', " "),
            PokemonMove {
                kind: kind.to_string(),
                power: fields[4].parse().ok(),
                accuracy: fields[6].parse().ok(),
                category: category.into(),
                ..Default::default()
            },
        );
    }
    if moves.is_empty() || profiles.is_empty() {
        return Err(AppError::new(502, "Dados complementares incompletos."));
    }
    crate::sqlx::query("INSERT INTO dex_supplements(source,data) VALUES('pogo',$1) ON CONFLICT(source) DO UPDATE SET data=excluded.data, refreshed_at=now()")
        .bind(json!({"go":profiles,"moves":moves})).execute(pool).await?;
    Ok(())
}
