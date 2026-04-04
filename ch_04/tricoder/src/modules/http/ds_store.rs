use crate::modules::{HttpFinding, HttpModule};


pub fn module() -> HttpModule {
    HttpModule {
        name: "http/ds_store",
        description: "Check for .DS_Store file disclosure",
        scan: Box::new(|client, endpoint| Box::pin(async move{
            let url = format!("{}/.DS_Store", endpoint);
            let res = client.get(&url).send().await?;

            if res.status().is_success() {
                return Ok(Some(HttpFinding::DsStoreFileDisclosure(url)));
            }
            Ok(None)
        }))
    }
}