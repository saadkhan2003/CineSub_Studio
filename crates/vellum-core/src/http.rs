//! Shared HTTP agent configuration for `ureq`.
//!
//! `ureq` 3.6 defaults to the `rustls` TLS provider even when the crate is
//! compiled with only the `native-tls` feature. HTTPS requests made with the
//! default config panic inside the connector ("provider is Rustls but feature
//! is not enabled"), so every Vellum HTTP agent must explicitly opt into
//! `TlsProvider::NativeTls`.

use ureq::config::ConfigBuilder;
use ureq::tls::{TlsConfig, TlsProvider};
use ureq::typestate::AgentScope;

/// TLS configuration selecting the compiled-in native-tls provider.
pub fn tls_config() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .build()
}

/// Start a `ureq` agent config with native-tls already selected.
pub fn agent_builder() -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder().tls_config(tls_config())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_builder_selects_native_tls() {
        assert_eq!(tls_config().provider(), TlsProvider::NativeTls);
        let agent = agent_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(1)))
            .build()
            .new_agent();
        let _ = agent;
    }

    #[test]
    #[ignore = "requires network access"]
    fn live_https_request_does_not_panic() {
        let agent = agent_builder()
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .build()
            .new_agent();
        let resp = agent
            .get("https://api.github.com/repos/saadkhan2003/Vellum/releases/latest")
            .header("User-Agent", "Vellum-Test")
            .call()
            .expect("HTTPS request should succeed");
        assert!(resp.status().is_success());
    }
}
