use anyhow::Result;
use clap::{Arg, Command};
use std::env;

mod cli;
mod common_ports;
mod dns;
mod error;
mod modules;
mod ports;

pub use error::Error;


fn main() -> Result<()> {
    // SAFETY: called before any threads are spawned, so no data race is possible.
    unsafe { env::set_var("RUST_LOG", "info,hickory_proto=error") };
    env_logger::init();

    let cli = Command::new(clap::crate_name!())
        .version(clap::crate_version!())
        .about("A fast, modular security scanner")
        .subcommand(Command::new("modules").about("List all modules"))
        .subcommand(
            Command::new("scan").about("Scan a target").arg(
                Arg::new("target")
                    .help("The domain name to scan")
                    .required(true)
                    .index(1),
            ),
        )
        .arg_required_else_help(true)
        .get_matches();

    if cli.subcommand_matches("modules").is_some() {
        cli::modules();
    } else if let Some(matches) = cli.subcommand_matches("scan") {
        let target = matches.get_one::<String>("target").unwrap();
        cli::scan(target)?;
    }

    Ok(())
}