use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/git_directory",
        description: "Check for .git/ directory listing",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}/.git/", endpoint);
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?;
            if body.contains("HEAD")
                && body.contains("refs")
                && body.contains("config")
                && body.contains("index")
                && body.contains("objects")
            {
                return Ok(Some(HttpFinding::GitDirectoryDisclosure(url)));
            }

            Ok(None)
        })),
    }
}
