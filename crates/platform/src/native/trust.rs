use std::sync::LazyLock;

use ureq::config::ConfigBuilder;
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::typestate::AgentScope;

static AUTHORITIES: LazyLock<RootCerts> = LazyLock::new(|| {
    let own = rustls_native_certs::load_native_certs();
    for error in &own.errors {
        log::warn!("some certificates of the system cannot be read: {error}");
    }
    log::debug!("the system brings {} certificates", own.certs.len());
    with_the_known(own.certs.iter().map(|certificate| Certificate::from_der(certificate).to_owned())).into()
});

fn with_the_known(own: impl Iterator<Item = Certificate<'static>>) -> Vec<Certificate<'static>> {
    let known = webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().map(|certificate| Certificate::from_der(certificate).to_owned());
    known.chain(own).collect()
}

pub fn agent() -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder().tls_config(TlsConfig::builder().root_certs(AUTHORITIES.clone()).build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authorities_of_the_system_join_the_known_ones() {
        let known = webpki_root_certs::TLS_SERVER_ROOT_CERTS.len();
        assert_eq!(with_the_known(std::iter::empty()).len(), known);
        let joined = with_the_known(std::iter::once(Certificate::from_der(b"own").to_owned()));
        assert_eq!((joined.len(), joined.last().map(|last| last.der())), (known + 1, Some(b"own".as_slice())));
    }
}
