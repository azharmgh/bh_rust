use crate::modules::{HttpFinding, HttpModule};


pub fn module() -> HttpModule {
    HttpModule {
        name: "http/etcunauthenticated",
        description: "Check for unauthenticated etcd disclosure",
        scan: Box::new ( | client, endpoint| Box::pin(async move {
            let url = format!("{}/version",endpoint);
            let res = client.get(&url).send().await?;
            if !res.status().is_success(){
                return Ok(None);
            }

            let body = res.text().await?; 
            match (
                body.contains(r#""etcdserver""#),
                body.contains(r#""etcdcluster""#),
                body.len() < 200,
            ){
                (true,true,true) => Ok(Some(HttpFinding::EtcUnauthenticatedAccess(url))),
                _ => Ok(None),
            }
             
        }))
    }
}