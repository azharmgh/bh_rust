use crate::modules::SubdomainModule;
use crate::Error;
use serde::Deserialize;
use std::collections::HashSet;
use url::Url;

#[derive(Clone, Debug, Deserialize)]
struct WebArchiveResponse(Vec<Vec<String>>);

pub fn module() -> SubdomainModule {
    SubdomainModule {
        name: "subdomains/webarchive",
        description: "Use web.archive.org to find subdomains",
        enumerate: Box::new(|domain| Box::pin(async move {
            let url = format!(
                "https://web.archive.org/cdx/search/cdx?matchType=domain&fl=original&output=json&collapse=urlkey&url={}",
                domain
            );
            let res = reqwest::get(&url).await?;

            if !res.status().is_success() {
                return Err(Error::InvalidHttpResponse("subdomains/webarchive".to_string()));
            }

            let response: WebArchiveResponse = match res.json().await {
                Ok(info) => info,
                Err(_) => return Err(Error::InvalidHttpResponse("subdomains/webarchive".to_string())),
            };

            let subdomains: HashSet<String> = response.0
                .into_iter()
                .flatten()
                .filter_map(|raw_url| {
                    Url::parse(&raw_url)
                        .ok()
                        .and_then(|parsed| parsed.host_str().map(|h| h.to_string()))
                })
                .collect();

            Ok(subdomains.into_iter().collect())
        })),
    }
}