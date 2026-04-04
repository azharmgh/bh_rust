use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/prometheus",
        description: "Check for exposed Prometheus dashboard",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = endpoint.to_string();
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?;
            if body.contains(r#"<title>Prometheus Time Series Collection and Processing Server</title>"#) {
                return Ok(Some(HttpFinding::PrometheusDashboardExposed(url)));
            }

            Ok(None)
        })),
    }
}
