mod crawler;
mod error;
mod processors;
mod spiders;

pub use error::Error;

use clap::{Arg, Command};
use crawler::Crawler;
use processors::print::PrintProcessor;
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,crawler=debug"),
    )
    .init();

    let cli = Command::new("crawler")
        .subcommand(Command::new("spiders").about("List available spiders"))
        .subcommand(
            Command::new("run")
                .about("Run a spider")
                .arg(Arg::new("spider").short('s').long("spider").required(true)),
        )
        .get_matches();

    match cli.subcommand() {
        Some(("spiders", _)) => {
            println!("github");
            println!("cvedetails");
            println!("local_test");
        }

        Some(("run", args)) => {
            let spider_name = args.get_one::<String>("spider").unwrap();
            let crawler = Crawler::new(Duration::from_millis(200), 2, 500);

            match spider_name.as_str() {
                "github" => {
                    let spider = Arc::new(spiders::github::GitHubSpider::new());
                    let processor = Arc::new(PrintProcessor);
                    crawler.run(spider, processor).await?;
                }
                "cvedetails" => {
                    let spider = Arc::new(spiders::cvedetails::CveSpider::new());
                    let processor = Arc::new(PrintProcessor);
                    crawler.run(spider, processor).await?;
                }
                "local_test" => {
                    let base = std::env::var("LOCAL_TEST_URL")
                        .unwrap_or_else(|_| "http://172.28.0.80".to_string());
                    let spider = Arc::new(spiders::local_test::LocalTestSpider::new(&base));
                    let processor = Arc::new(PrintProcessor);
                    crawler.run(spider, processor).await?;
                }
                name => return Err(Error::InvalidSpider(name.to_string()).into()),
            }
        }
        _ => {
            println!("Usage: crawler <spiders|run -s <spider>>");
        }
    }

    Ok(())
}
