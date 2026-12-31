//! Draws a few cards into a folder, to look at: `cargo run -p site-cards --example draw -- ../public /tmp/cards`.

use std::path::PathBuf;

use site_cards::chrome::Stat;
use site_cards::page_card::{self, Byline, PageCard};
use site_cards::{Boxed, Data, Env, Host};

struct Files;

impl Host for Files {
    fn page<'a>(&'a self, _: &'a str) -> Boxed<'a, Option<String>> {
        Box::pin(async { None })
    }
    fn own<'a>(&'a self, _: &'a str) -> Boxed<'a, Option<Vec<u8>>> {
        Box::pin(async { None })
    }
    fn remote<'a>(&'a self, _: &'a str, _: usize) -> Boxed<'a, Option<Vec<u8>>> {
        Box::pin(async { None })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let public = args.next().ok_or("public/")?;
    let out = args.next().ok_or("a folder to draw into")?;
    std::fs::create_dir_all(&out)?;
    let env = Env::open(Box::new(Files), Data::default(), public)?;
    let card = |name: &str, title: &str, subtitle: &str, story: bool| PageCard {
        key: name.into(),
        eyebrow: "Game hub".into(),
        title: title.into(),
        subtitle: subtitle.into(),
        stats: vec![Stat { value: "4.8".into(), label: "rating".into(), lead: true }, Stat::new("12", "reviews")],
        byline: Some(Byline { name: "Ada".into(), handle: Some("ada".into()), image: None }),
        path: Some("/games/altair".into()),
        story,
        ..PageCard::default()
    };
    let cards = [
        card(
            "latin",
            "Make it, play it, share it.",
            "A social-first home for original games, creative tools, music and learning. 🎮✨",
            false,
        ),
        card("art", "Altair", "Fly between the stars with friends.", false),
        card(
            "scripts",
            "اصنعها والعبها وشاركها",
            "बनाओ, खेलो, साझा करो। 做游戏，玩游戏，分享。ゲームを作る。게임 만들기 · Привет",
            false,
        ),
        card("story", "Make it, play it, share it.", "A social-first home for original games.", true),
    ];
    for mut data in cards {
        if data.key == "art" {
            data.art = Some("/images/og/default.png".into());
        }
        let name = data.key.clone();
        let started = std::time::Instant::now();
        let png = page_card::png(&env, data, std::time::Duration::ZERO).await.map_err(|why| format!("{why:?}"))?;
        println!("{name}: {} bytes in {:?}", png.len(), started.elapsed());
        std::fs::write(out.join(format!("{name}.png")), png)?;
    }
    Ok(())
}
