//! Writes what this crate answers for each address it is given, for the comparison with TypeScript
//! (compare/run.sh): `draw <bridge's shares, or -> <folder> <address>...`.

use site_api::db::Db;
use site_shares::{Build, Databases, Shares};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let build = args.next().ok_or("the build's file")?;
    let build: Option<Build> = if build == "-" { None } else { Some(serde_json::from_slice(&std::fs::read(build)?)?) };
    let out = std::path::PathBuf::from(args.next().ok_or("a folder")?);
    let db = Db::open(&std::env::var("DATABASE_URL")?, "DATABASE_POOL_SIZE")?;
    let shares = Shares::open(build, Some(Databases { db: db.clone(), read: db }));
    for address in args {
        let name = address.trim_start_matches('/').replace('/', "_");
        match shares.answer(&address, &Default::default()).await {
            Some(answer) => std::fs::write(out.join(name), answer.body())?,
            None => println!("{address}: left to Node"),
        }
    }
    Ok(())
}
