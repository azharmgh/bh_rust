use crate::error::Error;
use crate::spiders::{ScrapeResult, Spider};
use regex::Regex;
use reqwest::header::HeaderValue;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubItem {
    pub login: String,
    pub id: u64,
    pub node_id: String,
    pub html_url: String,
    pub avatar_url: String,
}

pub struct GitHubSpider {
    pub http_client: reqwest::Client,
    pub page_regex: regex::Regex,
    pub expected_number_of_results: usize,
}

impl GitHubSpider {
    pub fn new() -> Self {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            "Accept",
            HeaderValue::from_static("application/vnd.github.v3+json"),
        );

        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(6))
            .default_headers(headers)
            .user_agent("crawler/0.1")
            .build()
            .expect("Failed to build HTTP client");

        let page_regex = Regex::new(r"page=(\d+)").expect("invalid regex");
        Self {
            http_client,
            page_regex,
            expected_number_of_results: 100,
        }
    }
}

impl Spider for GitHubSpider {
    type Item = GitHubItem;

    fn name(&self) -> &str {
        "github"
    }

    fn start_urls(&self) -> Vec<String> {
        vec!["https://api.github.com/orgs/google/public_members?per_page=100&page=1".to_string()]
    }

    async fn scrape(&self, url: String) -> Result<ScrapeResult<Self::Item>, Error> {
        let items: Vec<GitHubItem> = self
            .http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?
            .json()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?;

        let next_urls = if items.len() == self.expected_number_of_results {
            // There might be more pages — extract current page and increment
            let caps = self
                .page_regex
                .captures(&url)
                .ok_or_else(|| Error::Internal("no page param in URL".to_string()))?;
            let current_page: usize = caps[1]
                .parse()
                .map_err(|e: std::num::ParseIntError| Error::Internal(e.to_string()))?;
            let next_url = self
                .page_regex
                .replace(&url, format!("page={}", current_page + 1))
                .to_string();
            vec![next_url]
        } else {
            vec![] // last page — fewer results than expected                                                                                    
        };

        Ok(ScrapeResult {
            items,
            urls: next_urls,
        })
    }
}
