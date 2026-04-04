use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/cve_2017_9506",
        description: "Check for Jira SSRF (CVE-2017-9506)",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!(
                "{}/plugins/servlet/oauth/users/icon-uri?consumerUri=https://google.com/robots.txt",
                endpoint
            );
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?.to_lowercase();
            if body.contains("user-agent:") && body.contains("disallow") {
                return Ok(Some(HttpFinding::CveJiraSsrf(url)));
            }

            Ok(None)
        })),
    }
}
