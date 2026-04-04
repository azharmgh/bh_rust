use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/kibana",
        description: "Check for unauthenticated Kibana access",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = endpoint.to_string();
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?;
            if body.contains(r#"id="kibana-body""#) || body.contains("Loading Kibana") {
                return Ok(Some(HttpFinding::KibanaUnauthenticatedAccess(url)));
            }

            Ok(None)
        })),
    }
}
