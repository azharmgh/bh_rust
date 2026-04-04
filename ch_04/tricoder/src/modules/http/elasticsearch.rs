use crate::modules::{HttpFinding, HttpModule};
use serde::Deserialize;

#[derive(Deserialize)]
struct ElasticsearchInfo {
    #[allow(dead_code)]
    name: String,
    #[allow(dead_code)]
    cluster_name: String,
    tagline: String,
}

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/elasticsearch",
        description: "Check for unauthenticated Elasticsearch access",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = endpoint.to_string();
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            if let Ok(info) = res.json::<ElasticsearchInfo>().await {
                if info.tagline.to_lowercase().contains("you know, for search") {
                    return Ok(Some(HttpFinding::ElasticsearchUnauthenticatedAccess(url)));
                }
            }

            Ok(None)
        })),
    }
}
