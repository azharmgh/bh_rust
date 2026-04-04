use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/traefik",
        description: "Check for exposed Traefik dashboard",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = endpoint.to_string();
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?;
            if (body.contains(r#"ng-app="traefik""#)
                && body.contains(r#"href="https://docs.traefik.io""#))
                || body.contains(r#"<title>Traefik</title>"#)
            {
                return Ok(Some(HttpFinding::TraefikDashboardExposed(url)));
            }

            Ok(None)
        })),
    }
}
