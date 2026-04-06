use reqwest::Client;
use select::document::Document;
use select::predicate::Name;

use crate::Error;
use crate::spiders::{ScrapeResult, Spider};

#[derive(Debug, Clone)]
pub struct PageItem {
    pub url: String,
    pub title: String,
}

pub struct LocalTestSpider {
    http_client: Client,
    base_url: String,
}

impl LocalTestSpider {
    pub fn new(base_url: &str) -> Self {
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(6))
            .user_agent("crawler/0.1")
            .build()
            .expect("failed to build HTTP client");

        Self {
            http_client,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }
}

impl Spider for LocalTestSpider {
    type Item = PageItem;

    fn name(&self) -> &str {
        "local_test"
    }

    fn start_urls(&self) -> Vec<String> {
        vec![format!("{}/index.html", self.base_url)]
    }

    async fn scrape(&self, url: String) -> Result<ScrapeResult<Self::Item>, Error> {
        let body = self
            .http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?
            .text()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?;

        let document = Document::from(body.as_str());

        // Extract page title
        let title = document
            .find(Name("title"))
            .next()
            .map(|n| n.text())
            .unwrap_or_default();

        let item = PageItem {
            url: url.clone(),
            title,
        };

        // Extract links and normalize to absolute URLs
        let mut urls = Vec::new();
        for link in document.find(Name("a")) {
            if let Some(href) = link.attr("href") {
                let absolute = if href.starts_with("http") {
                    href.to_string()
                } else if href.starts_with('/') {
                    format!("{}{}", self.base_url, href)
                } else {
                    // relative path — resolve against current URL's directory
                    let base = url.rfind('/').map(|i| &url[..i]).unwrap_or(&url);
                    format!("{}/{}", base, href)
                };
                urls.push(absolute);
            }
        }

        Ok(ScrapeResult {
            items: vec![item],
            urls,
        })
    }
}
