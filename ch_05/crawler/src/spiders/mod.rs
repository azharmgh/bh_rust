use crate::Error;
use std::future::Future;

pub mod cvedetails;
pub mod github;
pub mod local_test;

pub struct ScrapeResult<T> {
    pub items: Vec<T>,
    pub urls: Vec<String>,
}

pub trait Spider: Send + Sync {
    type Item: Send;

    fn name(&self) -> &str;
    fn start_urls(&self) -> Vec<String>;

    fn scrape(
        &self,
        url: String,
    ) -> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>> + Send;
}
