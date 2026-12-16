//! Per-launch TLS material: a fresh self-signed certificate (SANs
//! `localhost` + `127.0.0.1`, ECDSA P-256 via rcgen/ring — verified against
//! Windows Schannel `curl.exe --cacert` in the integration tests), a 256-bit
//! bearer token, and the unique temp files holding them. The temp files are
//! removed on clean shutdown and by drop cleanup when the owner goes away
//! (quit, or panic unwinding through `App` drop).

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::PathBuf;

use rcgen::{CertificateParams, KeyPair, date_time_ymd};

/// One generated cert/key pair, in the encodings each consumer needs: DER
/// for rustls, PEM for the files `curl --cacert` reads.
pub(crate) struct GeneratedCert {
    pub(crate) cert_der: Vec<u8>,
    pub(crate) cert_pem: String,
    pub(crate) key_der: Vec<u8>,
    pub(crate) key_pem: String,
}

/// Generate a self-signed loopback certificate for this launch only.
pub(crate) fn generate_cert() -> Result<GeneratedCert, rcgen::Error> {
    let key_pair = KeyPair::generate()?;
    let mut params = CertificateParams::new(vec!["localhost".to_owned(), "127.0.0.1".to_owned()])?;
    // Wide but conventional validity: rcgen's 1975..4096 defaults spell years
    // some verifiers ([webpki]) handle awkwardly; an ephemeral loopback cert
    // only needs to be valid while the app runs.
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(2045, 1, 1);
    let cert = params.self_signed(&key_pair)?;
    Ok(GeneratedCert {
        cert_der: cert.der().to_vec(),
        cert_pem: cert.pem(),
        key_der: key_pair.serialize_der(),
        key_pem: key_pair.serialize_pem(),
    })
}

/// A fresh 256-bit bearer token as 64 lowercase hex characters.
pub(crate) fn random_token() -> String {
    hex_encode(&rand::random::<[u8; 32]>())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// The cert/key temp files owned by a running server. Dropping removes both;
/// removal errors are ignored because shutdown must never fail on cleanup.
/// `key_path` is read only by test introspection (`#[cfg(test)]`), hence the
/// allowance: the fields exist for the drop side effect first.
#[allow(dead_code)]
pub(crate) struct TempCertFiles {
    pub(crate) cert_path: PathBuf,
    pub(crate) key_path: PathBuf,
}

impl TempCertFiles {
    fn remove(&self) {
        let _ = std::fs::remove_file(&self.cert_path);
        let _ = std::fs::remove_file(&self.key_path);
    }
}

impl Drop for TempCertFiles {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Write the PEM pair to unique OS-temp files (`create_new`, retried on the
/// vanishingly unlikely name collision). On any write error the partial pair
/// is removed again by the guard's drop.
pub(crate) fn write_temp_files(cert: &GeneratedCert) -> io::Result<TempCertFiles> {
    let (cert_path, cert_file) = create_unique_temp_file("cert")?;
    let mut files = TempCertFiles {
        cert_path,
        key_path: PathBuf::new(),
    };
    let mut cert_file = cert_file;
    cert_file.write_all(cert.cert_pem.as_bytes())?;
    let (key_path, mut key_file) = create_unique_temp_file("key")?;
    files.key_path = key_path;
    key_file.write_all(cert.key_pem.as_bytes())?;
    Ok(files)
}

fn create_unique_temp_file(kind: &str) -> io::Result<(PathBuf, std::fs::File)> {
    let directory = std::env::temp_dir();
    for _ in 0..16 {
        let unique: u64 = rand::random();
        let path = directory.join(format!(
            "bgmrat-api-{kind}-{}-{unique:016x}.pem",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique temp cert file name",
    ))
}

/// Length-independent comparison for bearer tokens: the loop always walks
/// both inputs so timing does not reveal the first differing position.
pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = (left.len() ^ right.len()) as u32;
    let len = left.len().max(right.len());
    for i in 0..len {
        let a = left.get(i).copied().unwrap_or(0);
        let b = right.get(i).copied().unwrap_or(0);
        diff |= u32::from(a ^ b);
    }
    diff == 0
}
