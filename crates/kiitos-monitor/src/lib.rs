//! Monitoring for Kiitos: check implementations, uptime math and alert
//! channels. Scheduling lives in the app (it needs the database and SSH).

pub mod checks;
pub mod notify;
pub mod ping;
pub mod snmp;
pub mod uptime;

pub use checks::{CheckConfig, CheckOutcome, CheckStatus, SshRunner, run_check};

/// Installs the `ring` crypto provider for rustls (once per process).
/// `ring` keeps Windows builds free of the aws-lc C toolchain.
#[allow(deprecated)]
pub fn init_crypto() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}
