use crate::modules::{HttpFinding, HttpModule};
use regex::Regex;

pub fn module() -> HttpModule {
    let regex = Regex::new(r#"\[branch "[^"]*"\]"#).unwrap();

    HttpModule {
        name: "http/git_config",
        description: "Check for .git/config file disclosure",
        scan: Box::new(move |client, endpoint| {
            let regex = regex.clone();
            Box::pin(async move {
                let url = format!("{}/.git/config", endpoint);
                let res = client.get(&url).send().await?;

                if !res.status().is_success() {
                    return Ok(None);
                }

                let body = res.text().await?;
                if regex.is_match(&body) {
                    return Ok(Some(HttpFinding::GitConfigDisclosure(url)));
                }

                Ok(None)
            })
        }),
    }
}
