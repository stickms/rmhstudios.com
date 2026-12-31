//! `lib/gifting/scheduled-gift.server.ts`, `deliverDueGifts`.

use site_api::coins::{self, Kind, Move};
use site_api::fail::Fail;
use site_api::id;
use site_api::notify::{self, Notice, Preview, Type};

use crate::Ctx;

pub async fn deliver_due(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.sgift.due",
            r#"select id from scheduled_gift where status = 'SCHEDULED' and "deliverAt" <= $1
               order by "deliverAt" limit 200"#,
            &[&ctx.now],
        )
        .await?;
    for row in &due {
        let id: String = row.try_get(0)?;
        if let Err(error) = deliver(ctx, &id).await {
            eprintln!("[jobs] scheduled-gifts: delivery failed for {id}: {error:?}");
        }
    }
    Ok(())
}

/// The claim, the item or the refund in one transaction; the notice after it.
async fn deliver(ctx: &Ctx, gift: &str) -> Result<(), Fail> {
    // Before the transaction: without the shop an item would be taken for gone and refunded.
    let app = ctx.app().await?;
    let tx = ctx.db.begin().await?;
    let claimed = tx
        .one(
            "jobs.sgift.claim",
            r#"update scheduled_gift set status = 'DELIVERED', "deliveredAt" = $2
               where id = $1 and status = 'SCHEDULED' and "deliverAt" <= $2
               returning "senderId", "recipientId", "itemId", price"#,
            &[&gift, &ctx.now],
        )
        .await?;
    let Some(row) = claimed else { return Ok(()) };
    let sender: String = row.try_get(0)?;
    let recipient: Option<String> = row.try_get(1)?;
    let item: String = row.try_get(2)?;
    let price: i32 = row.try_get(3)?;
    let shop = &app.build.shop;
    let name = shop.text(&item, "name");
    let owns = match &recipient {
        Some(recipient) => tx
            .one(
                "jobs.sgift.owns",
                r#"select 1 from user_inventory where "userId" = $1 and "itemId" = $2"#,
                &[recipient, &item],
            )
            .await?
            .is_some(),
        None => false,
    };

    match (&recipient, shop.item(&item)) {
        (Some(recipient), Some(_)) if !owns => {
            let kind = shop.text(&item, "kind").ok_or_else(|| Fail::broke(format_args!("{item} has no kind")))?;
            tx.all(
                "jobs.sgift.give",
                r#"insert into user_inventory (id, "userId", "itemId", kind)
                   values ($1, $2, $3, $4::text::"ShopItemKind")"#,
                &[&id::cuid(), recipient, &item, &kind],
            )
            .await?;
            tx.commit().await?;
            notify::create(
                app,
                &Notice {
                    actor: Some(&sender),
                    entity: Some(("sgift", gift)),
                    preview: Preview::key("gift-waiting", vec![]),
                    link: Some("/wallet?tab=gifts"),
                    ..Notice::new(recipient, Type::System)
                },
            )
            .await;
        }
        _ => {
            tx.all(
                "jobs.sgift.refunded",
                r#"update scheduled_gift set status = 'REFUNDED', "deliveredAt" = null
                   where id = $1 and status = 'DELIVERED'"#,
                &[&gift],
            )
            .await?;
            let key = format!("sgift-refund:{gift}");
            let movement = Move::new(Kind::Gift).note("Scheduled gift refunded").about("sgift", gift).key(&key);
            coins::credit(&tx, &sender, i64::from(price), movement).await?;
            tx.commit().await?;
            notify::create(
                app,
                &Notice {
                    entity: Some(("sgift", gift)),
                    preview: Preview::key("gift-refunded", vec![("item", name.unwrap_or(&item).into())]),
                    link: Some("/wallet?tab=gifts"),
                    ..Notice::new(&sender, Type::System)
                },
            )
            .await;
        }
    }
    Ok(())
}
