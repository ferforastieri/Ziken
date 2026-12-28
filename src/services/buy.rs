use crate::{
    error::{AppError, AppResult},
    sqlx::{PgPool, Row, types::Json},
    types::{BuyCard, BuyLot, BuyOrder, Store},
};
use serde_json::{Value, json};

pub async fn store(pool: &PgPool, user: Option<i64>, admin: bool) -> AppResult<Value> {
    let stock = crate::sqlx::query(
        "SELECT s.id,s.title,s.kind,s.cents,cardinality(s.cards) AS quantity,
        CASE WHEN s.kind!='pack' THEN c.image END AS image,
        CASE WHEN s.kind!='pack' THEN s.cards ELSE ARRAY[]::text[] END AS contents FROM buy_stock s
        JOIN cards c ON c.id=s.cards[1] WHERE s.order_id IS NULL AND s.listed ORDER BY s.kind,s.id",
    )
    .fetch_all(pool)
    .await?
    .iter()
    .map(|r| BuyLot {
        id: r.get("id"),
        title: r.get("title"),
        kind: r.get("kind"),
        cents: r.get("cents"),
        quantity: r.get("quantity"),
        image: r.get("image"),
        contents: r.get("contents"),
    })
    .collect();
    // Never send unrevealed cards to the storefront, including to a different logged-in customer.
    let orders=crate::sqlx::query("SELECT o.id,o.title,o.amount,o.status,coalesce(o.customer=$1,false) AS mine,
        CASE WHEN $2 THEN u.email END AS email,
        coalesce(bool_or(s.kind='pack'),false) AS sealed,coalesce(sum(cardinality(s.cards)),0)::bigint AS quantity,
        (SELECT coalesce(jsonb_agg(jsonb_build_object('id',p.id,'name',coalesce(c.name,p.id),'image',c.image)
            ORDER BY b.id,p.n),'[]'::jsonb) FROM buy_stock b CROSS JOIN LATERAL unnest(b.cards) WITH ORDINALITY p(id,n)
            LEFT JOIN cards c ON c.id=p.id WHERE b.order_id=o.id AND (b.kind!='pack' OR p.n<=o.revealed OR ($2 AND o.customer IS DISTINCT FROM $1))) AS visible
        FROM buy_orders o LEFT JOIN buy_stock s ON s.order_id=o.id LEFT JOIN users u ON u.id=o.customer
        WHERE o.customer=$1 OR ($2 AND o.status='reserved')
        GROUP BY o.id,u.email ORDER BY (o.status='reserved') DESC,o.id DESC")
        .bind(user).bind(admin).fetch_all(pool).await?.iter().map(|r|BuyOrder{
            id:r.get("id"),title:r.get("title"),amount:r.get("amount"),status:r.get("status"),mine:r.get("mine"),email:r.get("email"),
            quantity:r.get("quantity"),cards:r.get::<Json<Vec<BuyCard>>,_>("visible").0,sealed:r.get("sealed")
        }).collect();
    Ok(json!(Store {
        stock,
        orders,
        signed_in: user.is_some(),
        admin
    }))
}

fn conflict() -> AppError {
    AppError::new(409, "O estoque ou o pedido mudou. Atualize a loja.")
}
pub async fn change(pool: &PgPool, user: i64, admin: bool, body: &Value) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let id = body["id"].as_i64().unwrap_or_default();
    match body["action"].as_str().unwrap_or_default() {
        "list" if admin => {
            let title = body["title"].as_str().unwrap_or_default().trim();
            let kind = body["kind"].as_str().unwrap_or_default();
            let cents = body["cents"].as_i64().unwrap_or_default();
            let cards: Vec<String> = serde_json::from_value(body["cards"].clone()).map_err(|_| conflict())?;
            if !(1..=100).contains(&title.chars().count())
                || !(1..=500).contains(&cards.len())
                || !(1..=i64::from(i32::MAX)).contains(&cents)
                || !matches!(kind, "collection" | "custom" | "pack")
                || (kind == "custom" && cards.len() != 1)
            {
                return Err(AppError::new(
                    422,
                    "Confira o título, o preço e a quantidade de cartas.",
                ));
            }
            let added=crate::sqlx::query("INSERT INTO buy_stock(title,kind,cents,cards) SELECT $1,$2,$3,$4
                WHERE NOT EXISTS(SELECT 1 FROM unnest($4::text[]) entry WHERE NOT EXISTS(SELECT 1 FROM cards c WHERE c.id=entry AND c.domain='tcg'))")
                .bind(title).bind(kind).bind(cents as i32).bind(cards).execute(&mut *tx).await?;
            if added.rows_affected() == 0 {
                return Err(AppError::new(422, "Use apenas códigos de cartas TCG do catálogo."));
            }
        }
        "withdraw" if admin => {
            let changed =
                crate::sqlx::query("UPDATE buy_stock SET listed=false WHERE id=$1 AND order_id IS NULL AND listed")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            if changed.rows_affected() == 0 {
                return Err(conflict());
            }
        }
        "reserve" => {
            let ids: Vec<i64> = serde_json::from_value(body["lots"].clone()).map_err(|_| conflict())?;
            if !(1..=30).contains(&ids.len()) {
                return Err(conflict());
            }
            let lots=crate::sqlx::query("SELECT id,title,kind,cents FROM buy_stock s WHERE id=ANY($1) AND order_id IS NULL AND listed
                AND NOT EXISTS(SELECT 1 FROM unnest(s.cards) entry WHERE NOT EXISTS(SELECT 1 FROM cards c WHERE c.id=entry AND c.domain='tcg'))
                ORDER BY id FOR UPDATE").bind(&ids).fetch_all(&mut *tx).await?;
            if lots.len() != ids.len() || (lots.len() > 1 && lots.iter().any(|r| r.get::<&str, _>("kind") != "custom"))
            {
                return Err(conflict());
            }
            let amount = lots.iter().map(|r| i64::from(r.get::<i32, _>("cents"))).sum::<i64>();
            if body["amount"] != amount {
                return Err(conflict());
            }
            let title = if lots.len() == 1 {
                lots[0].get::<&str, _>("title")
            } else {
                "Pacote personalizado"
            };
            let order: i64 = crate::sqlx::query_scalar(
                "INSERT INTO buy_orders(customer,title,amount) VALUES($1,$2,$3)
                ON CONFLICT DO NOTHING RETURNING id",
            )
            .bind(user)
            .bind(title)
            .bind(amount)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::new(409, "Você já tem uma reserva em aberto."))?;
            crate::sqlx::query("UPDATE buy_stock SET order_id=$1 WHERE id=ANY($2)")
                .bind(order)
                .bind(&ids)
                .execute(&mut *tx)
                .await?;
        }
        "open" => {
            let n = body["shown"].as_i64().unwrap_or(-1);
            let result = crate::sqlx::query(
                "UPDATE buy_orders o SET revealed=revealed+1 FROM buy_stock s
                WHERE o.id=$1 AND o.customer=$2 AND s.order_id=o.id AND s.kind='pack' AND o.status!='cancelled'
                AND o.revealed::bigint=$3 AND o.revealed<cardinality(s.cards)",
            )
            .bind(id)
            .bind(user)
            .bind(n)
            .execute(&mut *tx)
            .await?;
            if result.rows_affected() != 1 {
                return Err(conflict());
            }
        }
        "ship" | "cancel" if admin => {
            let cancel = body["action"] == "cancel";
            let revealed: i32 = crate::sqlx::query_scalar(
                "UPDATE buy_orders SET status=$2 WHERE id=$1 AND status='reserved' RETURNING revealed",
            )
            .bind(id)
            .bind(if cancel { "cancelled" } else { "shipped" })
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(conflict)?;
            // Open packs must be checked and repacked by the seller before being relisted.
            if cancel && revealed == 0 {
                crate::sqlx::query("UPDATE buy_stock SET order_id=NULL WHERE order_id=$1")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        _ => return Err(AppError::forbidden("Operação indisponível.")),
    }
    tx.commit().await?;
    Ok(())
}
