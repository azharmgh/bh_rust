use crate::{
    model::{CrtShEntry, Subdomain},
    Error,
};
use futures::future::join_all;
use reqwest::Client;
use std::{collections::HashSet, time::Duration};
use trust_dns_resolver::{
    config::{ResolverConfig, ResolverOpts},
    TokioAsyncResolver,
};

pub async fn enumerate(http_client: &Client, target: &str) -> Result<Vec<Subdomain>, Error> {
    let entries: Vec<CrtShEntry> = http_client
        .get(&format!("https://crt.sh/?q=%25.{}&output=json", target))
        .send()
        .await?
        .json()
        .await?;

    // clean and dedup results
    let subdomains: Vec<Subdomain> = entries
        .into_iter()
        .flat_map(|entry| {
            entry
                .name_value
                .split('\n')
                .map(|subdomain| subdomain.trim().to_string())
                .collect::<Vec<String>>()
        })
        .filter(|subdomain| subdomain != target)
        .filter(|subdomain| !subdomain.contains('*'))
        .chain(std::iter::once(target.to_string()))
        .collect::<HashSet<String>>()
        .into_iter()
        .map(|domain| Subdomain {
            domain,
            open_ports: Vec::new(),
        })
        .collect();

    // resolve all subdomains concurrently, then filter
    let resolve_results = join_all(subdomains.iter().map(resolves)).await;

    let subdomains = subdomains
        .into_iter()
        .zip(resolve_results)
        .filter(|(_, resolves)| *resolves)
        .map(|(subdomain, _)| subdomain)
        .collect();

    Ok(subdomains)
}

pub async fn resolves(domain: &Subdomain) -> bool {
    let opts = {
        let mut o = ResolverOpts::default();
        o.timeout = Duration::from_secs(4);
        o
    };

    let dns_resolver = TokioAsyncResolver::tokio(ResolverConfig::default(), opts);

    dns_resolver
        .lookup_ip(domain.domain.as_str())
        .await
        .is_ok()
}
