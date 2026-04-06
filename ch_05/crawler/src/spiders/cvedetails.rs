use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::spiders::{ScrapeResult, Spider};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cve {
    pub cve_id: String,
    pub summary: String,
    pub cvss: Option<f64>,
    pub cwe_id: Option<String>,
    pub published: String,
    pub modified: String,
    pub references: Vec<String>,
}

/// Raw JSON record from cve.circl.lu/api/last
#[derive(Debug, Deserialize)]
struct CveRecord {
    id: String,
    #[serde(default)]
    summary: String,
    cvss: Option<f64>,
    #[serde(rename = "cwe")]
    cwe_id: Option<String>,
    #[serde(rename = "Published")]
    published: String,
    #[serde(rename = "Modified")]
    modified: String,
    #[serde(default)]
    references: Vec<String>,
}

impl From<CveRecord> for Cve {
    fn from(r: CveRecord) -> Self {
        Self {
            cve_id: r.id,
            summary: r.summary,
            cvss: r.cvss,
            cwe_id: r.cwe_id,
            published: r.published,
            modified: r.modified,
            references: r.references,
        }
    }
}

pub struct CveSpider {
    http_client: Client,
}

impl CveSpider {
    pub fn new() -> Self {
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(6))
            .user_agent("crawler/0.1")
            .build()
            .expect("failed to build HTTP client");

        Self { http_client }
    }
}

impl Spider for CveSpider {
    type Item = Cve;

    fn name(&self) -> &str {
        "cvedetails"
    }

    fn start_urls(&self) -> Vec<String> {
        vec!["https://cve.circl.lu/api/last".to_string()]
    }

    async fn scrape(&self, url: String) -> Result<ScrapeResult<Self::Item>, Error> {
        let records: Vec<CveRecord> = self
            .http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?
            .json()
            .await
            .map_err(|e| Error::HTTPRequestFailed(e.to_string()))?;

        let items: Vec<Cve> = records.into_iter().map(Cve::from).collect();

        Ok(ScrapeResult {
            items,
            urls: vec![], // no pagination — /api/last returns a single batch
        })
    }
}
