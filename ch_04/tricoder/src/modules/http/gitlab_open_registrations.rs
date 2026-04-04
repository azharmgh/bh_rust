use crate::modules::{HttpFinding, HttpModule};


pub fn module() -> HttpModule {
    HttpModule{
        name: "http/gitlab_open_registrations",
        description: "Check for gitlab open registration",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}", endpoint);
            let res = client.get(&url).send().await?;
            if !res.status().is_success() {
                return Ok(None);                                                                                                                             
            } 
            
            let body = res.text().await?;
            match (
                body.contains("This is a self-managed instance of Gitlab"),
                body.contains("Register")
            ){
                (true,true) => Ok(Some(HttpFinding::GitLabOpenRegistration(url))),
                _ => Ok(None),
            }
           
         
        }))
    }
}