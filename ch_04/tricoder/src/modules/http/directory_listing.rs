use crate::modules::{HttpFinding, HttpModule};
use regex::Regex;

pub fn module() -> HttpModule {
    let regex = Regex::new(r"<title>Index of .*</title>").unwrap();

    HttpModule {
        name: "http/directory_listing",
        description: "Check for enabled directory listing",
        scan: Box::new(move |client, endpoint| {
            let regex = regex.clone();
            Box::pin(async move {
                let url = endpoint.to_string();
                let res = client.get(&url).send().await?;

                if !res.status().is_success() {
                    return Ok(None);
                }

                let body = res.text().await?;
                if regex.is_match(&body) {
                    return Ok(Some(HttpFinding::DirectoryListingDisclosure(url)));
                }

                Ok(None)
            })
        }),
    }
}
