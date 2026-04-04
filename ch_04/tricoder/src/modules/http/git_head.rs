use crate::modules::{HttpFinding, HttpModule};


pub fn module() -> HttpModule {
    HttpModule{
       name: "http/git_head",
       description: "Check for .git/HEAD disclosure",
       scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}/.git/HEAD", endpoint);
            let res = client.get(&url).send().await?;

            if res.status().is_success(){
                return Ok(Some(HttpFinding::GitHeadDisclosure(url)));
            }
            Ok(None)
       }))

    }



}