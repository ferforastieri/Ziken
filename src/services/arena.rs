use super::{damage, teams};
use crate::{
    db::random_token,
    error::{AppError, AppResult},
    sqlx::{PgPool, Row, types::Json},
    types::TeamSlot,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Default, Serialize, Deserialize)]
struct Side {
    roster: Vec<TeamSlot>,
    hp: Vec<i32>,
    active: usize,
    choice: Option<String>,
    guarded: bool,
}

impl Side {
    fn actions(&self) -> Vec<(String, String)> {
        let mut out = vec![("strike".into(), "Impacto · 22".into())];
        if !self.guarded {
            out.push(("guard".into(), "Defesa · reduz 75%".into()));
        }
        for (i, name) in self.roster[self.active].moves.iter().enumerate() {
            if let Some(spec) = damage::move_spec(name) {
                out.push((
                    format!("move{i}"),
                    format!(
                        "{} · {} · poder {}",
                        spec.name,
                        crate::format::type_label(spec.move_type),
                        spec.power
                    ),
                ));
            }
        }
        for (i, hp) in self.hp.iter().enumerate() {
            if i != self.active && *hp > 0 {
                out.push((
                    format!("swap{i}"),
                    format!("Trocar · {}", crate::format::title_case(&self.roster[i].species)),
                ));
            }
        }
        out
    }
    fn receive(&mut self, hit: i32) {
        self.hp[self.active] = (self.hp[self.active] - hit).max(0);
        if self.hp[self.active] == 0
            && let Some(next) = self.hp.iter().position(|h| *h > 0)
        {
            self.active = next;
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Match {
    sides: [Side; 2],
    turn: i64,
    log: Vec<String>,
    outcome: Option<String>,
}

impl Match {
    fn view(&self, idx: usize, code: &str) -> Value {
        let side = &self.sides[idx];
        let ready = !self.sides[1].hp.is_empty();
        let actions = if ready && self.outcome.is_none() && side.choice.is_none() {
            side.actions()
        } else {
            vec![]
        };
        let sides = self
            .sides
            .iter()
            .enumerate()
            .map(|(player, side)| {
                let names = side
                    .roster
                    .iter()
                    .enumerate()
                    .map(|(slot, member)| {
                        (player == idx || slot == side.active).then(|| crate::format::title_case(&member.species))
                    })
                    .collect::<Vec<_>>();
                json!({"active":side.active, "hp":side.hp, "names":names})
            })
            .collect::<Vec<_>>();
        json!({"code":code,"side":idx+1,"turn":self.turn,"log":self.log,"outcome":self.outcome,
            "ready":ready,"actions":actions,"sides":sides})
    }

    async fn resolve(&mut self, pool: &PgPool) -> AppResult<()> {
        let mut labels = Vec::new();
        for side in &mut self.sides {
            let action = side.choice.as_deref().unwrap_or_default();
            labels.push(
                side.actions()
                    .into_iter()
                    .find(|(id, _)| id == action)
                    .ok_or_else(AppError::not_found)?
                    .1,
            );
            if let Some(index) = action.strip_prefix("swap") {
                side.active = index.parse().map_err(AppError::internal)?;
            }
            side.guarded = action == "guard";
        }
        let mut hits = [0, 0];
        for (i, side) in self.sides.iter().enumerate() {
            let target = &self.sides[1 - i];
            let hit = match side.choice.as_deref() {
                Some("strike") => 22,
                Some(key) if key.starts_with("move") => {
                    let move_index = key[4..].parse::<usize>().map_err(AppError::internal)?;
                    let result = damage::calculate(
                        pool,
                        &side.roster[side.active],
                        &target.roster[target.active].species,
                        &side.roster[side.active].moves[move_index],
                        "",
                        "",
                        false,
                    )
                    .await?;
                    ((result.percent_min + result.percent_max) / 2.).round().clamp(0., 100.) as i32
                }
                _ => 0,
            };
            hits[1 - i] = if target.guarded { hit / 4 } else { hit };
        }
        for (side, hit) in self.sides.iter_mut().zip(hits) {
            side.receive(hit);
            side.choice = None;
        }
        self.log.insert(
            0,
            format!(
                "T{}   1 · {} ({} dano)   /   2 · {} ({} dano)",
                self.turn, labels[0], hits[1], labels[1], hits[0]
            ),
        );
        self.log.truncate(12);
        self.turn += 1;
        let health = self.sides.each_ref().map(|s| s.hp.iter().sum::<i32>());
        if health.contains(&0) || self.turn > 60 {
            self.outcome = Some(
                match health[0].cmp(&health[1]) {
                    std::cmp::Ordering::Equal => "Empate",
                    std::cmp::Ordering::Greater => "Vitória do lado 1",
                    _ => "Vitória do lado 2",
                }
                .into(),
            );
        }
        Ok(())
    }
}

pub async fn play(pool: &PgPool, user: i64, body: &Value) -> AppResult<Value> {
    let action = body["action"].as_str().unwrap_or_default();
    let team = if matches!(action, "create" | "join") {
        let id = body["team"].as_i64().unwrap_or_default();
        let (team, _) = teams::view_for_request(pool, id)
            .await?
            .filter(|(t, owner)| *owner == user && !t.slots.is_empty())
            .ok_or_else(|| AppError::new(422, "Escolha um dos seus times."))?;
        Side {
            hp: vec![100; team.slots.len()],
            roster: team.slots,
            ..Default::default()
        }
    } else {
        Side::default()
    };
    if action == "create" {
        let code = random_token()[..12].to_owned();
        let game = Match {
            sides: [team, Side::default()],
            turn: 1,
            ..Default::default()
        };
        crate::sqlx::query("DELETE FROM arena_matches WHERE updated_at<now()-interval '1 day'")
            .execute(pool)
            .await?;
        crate::sqlx::query("INSERT INTO arena_matches(code,host,state) VALUES($1,$2,$3)")
            .bind(&code)
            .bind(user)
            .bind(Json(&game))
            .execute(pool)
            .await?;
        return Ok(game.view(0, &code));
    }
    // The room heading displays uppercase. Accept either case when typing an invitation.
    let normalized = body["code"].as_str().unwrap_or("").trim().to_ascii_lowercase();
    let code = normalized.as_str();
    if action == "watch" {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    }
    let row = crate::sqlx::query(
        "SELECT host,guest,state FROM arena_matches WHERE code=$1 AND updated_at>=now()-interval '1 day'",
    )
    .bind(code)
    .fetch_optional(pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    let host = row.get::<i64, _>("host");
    let mut guest = row.get::<Option<i64>, _>("guest");
    let mut game = row.get::<Json<Match>, _>("state").0;
    let previous = row.get::<Json<Value>, _>("state");
    let idx = usize::from(host != user);
    if action == "join" && idx == 1 && guest.is_none() && game.outcome.is_none() {
        guest = Some(user);
        game.sides[1] = team;
    } else {
        if idx == 1 && guest != Some(user) {
            return Err(AppError::not_found());
        }
        if matches!(action, "read" | "watch" | "join") {
            return Ok(game.view(idx, code));
        }
        if game.outcome.is_some() || body["turn"] != game.turn {
            return Err(AppError::new(409, "Atualize a partida."));
        }
        let side = &mut game.sides[idx];
        if action == "quit" {
            game.outcome = Some(format!("Lado {} desistiu", idx + 1));
        } else if guest.is_some() && side.choice.is_none() && side.actions().iter().any(|(k, _)| k == action) {
            side.choice = Some(action.into());
            if game.sides.iter().all(|s| s.choice.is_some()) {
                game.resolve(pool).await?;
            }
        } else {
            return Err(AppError::new(409, "Ação indisponível. Atualize a partida."));
        }
    }
    // Compare the entire previous state so a simultaneous choice cannot overwrite the other player's turn.
    let changed =
        crate::sqlx::query("UPDATE arena_matches SET state=$1,guest=$2,updated_at=now() WHERE code=$3 AND state=$4")
            .bind(Json(&game))
            .bind(guest)
            .bind(code)
            .bind(previous)
            .execute(pool)
            .await?
            .rows_affected();
    if changed == 0 {
        return Err(AppError::new(409, "A partida mudou. Atualize e jogue novamente."));
    }
    Ok(game.view(idx, code))
}

#[test]
fn visible_roster_keeps_the_other_bench_and_choices_private() {
    let mut game = Match::default();
    game.sides[0].roster = ["alpha", "beta"]
        .map(|name| TeamSlot {
            species: name.into(),
            ..Default::default()
        })
        .to_vec();
    game.sides[0].hp = vec![100, 100];
    game.sides[0].choice = Some("swap1".into());
    let guest = game.view(1, "room");
    assert_eq!(guest["sides"][0]["names"], json!(["Alpha", null]));
    assert!(guest["sides"][0].get("choice").is_none());
    assert_eq!(game.view(0, "room")["sides"][0]["names"], json!(["Alpha", "Beta"]));
}
