use crate::Error;
use reqwest::Client;
use std::future::Future;
use std::pin::Pin;

mod http;
mod subdomains;

// Type alias for boxed futures -- keeps signatures readable
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

// ---- Data types ----

#[derive(Debug, Clone)]
pub struct Subdomain {
    pub domain: String,
    pub open_ports: Vec<Port>,
}

#[derive(Debug, Clone)]
pub struct Port {
    pub port: u16,
    pub is_open: bool,
    pub findings: Vec<HttpFinding>,
}

#[derive(Debug, Clone)]
pub enum HttpFinding {
    DotEnvFileDisclosure(String),
    DsStoreFileDisclosure(String),
    DirectoryListingDisclosure(String),
    GitHeadDisclosure(String),
    EtcUnauthenticatedAccess(String),
    GitLabOpenRegistration(String),
    GitDirectoryDisclosure(String),
    ElasticsearchUnauthenticatedAccess(String),
    PrometheusDashboardExposed(String),
    TraefikDashboardExposed(String),
    KibanaUnauthenticatedAccess(String),
    GitConfigDisclosure(String),
    CveJiraSsrf(String),
    CveDrupalgeddon2(String),
}

// ---- Module structs ----

pub struct SubdomainModule {
    pub name: &'static str,
    pub description: &'static str,
    pub enumerate: Box<dyn Fn(&str) -> BoxFuture<'_, Result<Vec<String>, Error>> + Send + Sync>,
}

pub struct HttpModule {
    pub name: &'static str,
    pub description: &'static str,
    pub scan: Box<dyn for<'a> Fn(&'a Client, &'a str) -> BoxFuture<'a, Result<Option<HttpFinding>, Error>> + Send + Sync>,
}

// ---- Registry functions ----

pub fn all_subdomains_modules() -> Vec<SubdomainModule> {
    vec![
        subdomains::crtsh_module(),
    ]
}

pub fn all_http_modules() -> Vec<HttpModule> {
    vec![
        http::dotenv_module(),
        http::ds_store_module(),
        http::git_head_module(),
        http::etc_unauthenticated_module(),
        http::gitlab_open_registration_module(),
        http::git_directory_module(),
        http::elasticsearch_module(),
        http::prometheus_module(),
        http::traefik_module(),
        http::kibana_module(),
        http::git_config_module(),
        http::directory_listing_module(),
        http::cve_2017_9506_module(),
        http::cve_2018_7600_module(),
    ]
}