use reqwest::{redirect, Client};
use std::{env, time::Duration};

mod common_ports;
mod error;
pub use error::Error;
mod model;
mod ports;
mod subdomains;
use model::Subdomain;

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    let args: Vec<String> = env::args().collect();

    if args.len() != 2 {
        return Err(Error::CliUsage.into());
    }

    let target = args[1].as_str();

    let http_timeout = Duration::from_secs(5);
    let http_client = Client::builder()
        .redirect(redirect::Policy::limited(4))
        .timeout(http_timeout)
        .build()?;

    let subdomains = subdomains::enumerate(&http_client, target).await?;

    // scan ports concurrently for all subdomains
    let mut handles = Vec::new();
    for subdomain in subdomains {
        handles.push(tokio::spawn(
            async move { ports::scan_ports(subdomain).await },
        ));
    }

    let mut scan_results: Vec<Subdomain> = Vec::new();
    for handle in handles {
        scan_results.push(handle.await?);
    }

    for subdomain in &scan_results {
        println!("{}:", &subdomain.domain);
        for port in &subdomain.open_ports {
            println!("    {}", port.port);
        }
        println!();
    }

    Ok(())
}
