use crate::modules::Subdomain;
use std::sync::Arc;
use std::time::Duration;
use hickory_resolver::{
    config::{ResolverConfig, ResolverOpts},
    name_server::TokioConnectionProvider,
    TokioResolver,
};

pub type Resolver = Arc<TokioResolver>;

pub fn new_resolver() -> Resolver {
    // Use the system's /etc/resolv.conf so we pick up the container's DNS (172.28.0.53)
    // Falls back to Google DNS if system config can't be read
    let mut builder = TokioResolver::builder_tokio()
        .unwrap_or_else(|_| {
            TokioResolver::builder_with_config(
                ResolverConfig::default(),
                TokioConnectionProvider::default(),
            )
        });
    builder.options_mut().timeout = Duration::from_secs(4);

    Arc::new(builder.build())
}

pub async fn resolves(dns_resolver: &Resolver, domain: Subdomain) -> Option<Subdomain> {
    if dns_resolver.lookup_ip(domain.domain.as_str()).await.is_ok() {
        return Some(domain);
    }
    None
}