use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/dotenv",
        description: "Check for .env file disclosure",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}/.env", endpoint);
            let res = client.get(&url).send().await?;

            if res.status().is_success() {
                return Ok(Some(HttpFinding::DotEnvFileDisclosure(url)));
            }

            Ok(None)
        })),
    }
}