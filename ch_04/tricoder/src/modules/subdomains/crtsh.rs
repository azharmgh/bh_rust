use crate::modules::SubdomainModule;
use crate::Error;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Deserialize, Clone)]
struct CrtShEntry {
    name_value: String,
}

pub fn module() -> SubdomainModule {
    SubdomainModule {
        name: "subdomains/crtsh",
        description: "Use crt.sh to find subdomains",
        enumerate: Box::new(|domain| Box::pin(async move {
            let url = format!("https://crt.sh/?q=%25.{}&output=json", domain);
            let res = reqwest::get(&url).await?;

            if !res.status().is_success() {
                return Err(Error::InvalidHttpResponse("subdomains/crtsh".to_string()));
            }

            let entries: Vec<CrtShEntry> = match res.json().await {
                Ok(info) => info,
                Err(_) => return Err(Error::InvalidHttpResponse("subdomains/crtsh".to_string())),
            };

            let subdomains: HashSet<String> = entries
                .into_iter()
                .flat_map(|entry| {
                    entry.name_value
                        .split('\n')
                        .map(|s| s.trim().to_string())
                        .collect::<Vec<String>>()
                })
                .filter(|s| !s.contains('*'))
                .collect();

            Ok(subdomains.into_iter().collect())
        })),
    }
}