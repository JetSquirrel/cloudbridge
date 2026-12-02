//! Shared AWS Signature Version 4 signing utilities.
//!
//! Used by the S3 export client (`s3.rs`) and the EC2 action client
//! (`aws_ec2.rs`), keeping AWS signing pure Rust with zero AWS SDK crates.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// Everything a SigV4 authorization header is computed from.
pub struct SigV4Request<'a> {
    pub service: &'a str,
    pub region: &'a str,
    pub key_id: &'a str,
    pub secret: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a [(String, String)],
    /// The headers that will be sent and signed (must include `host` and
    /// `x-amz-date`); they are sorted internally.
    pub headers: &'a [(String, String)],
    pub amz_date: &'a str,
    /// The hex SHA-256 of the body, or `UNSIGNED-PAYLOAD` for S3 HTTPS
    /// requests.
    pub payload_hash: &'a str,
}

/// AWS Signature Version 4, header-based auth.
pub fn sigv4_authorization(request: &SigV4Request<'_>) -> String {
    let date_stamp = &request.amz_date[..8];
    let scope = format!(
        "{date_stamp}/{}/{}/aws4_request",
        request.region, request.service
    );

    let mut params: Vec<(String, String)> = request.query.to_vec();
    params.sort();
    let canonical_query: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode(k), uri_encode(v)))
        .collect();

    let mut signed: Vec<(String, String)> = request.headers.to_vec();
    signed.sort();
    let canonical_headers: String = signed.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed_headers: Vec<&str> = signed.iter().map(|(k, _)| k.as_str()).collect();
    let signed_headers = signed_headers.join(";");
    let canonical_request = format!(
        "{}\n{}\n{}\n{canonical_headers}\n{signed_headers}\n{}",
        request.method,
        request.path,
        canonical_query.join("&"),
        request.payload_hash
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        request.amz_date,
        sha256_hex(canonical_request.as_bytes())
    );

    let k_date = hmac_sha256(
        format!("AWS4{}", request.secret).as_bytes(),
        date_stamp.as_bytes(),
    );
    let k_region = hmac_sha256(&k_date, request.region.as_bytes());
    let k_service = hmac_sha256(&k_region, request.service.as_bytes());
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex_lower(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        request.key_id
    )
}

/// RFC 3986 unreserved characters pass through; everything else is
/// percent-encoded.
pub fn uri_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Like [`uri_encode`] but for a canonical URI path, where `/` separates
/// segments and stays literal.
pub fn uri_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex_lower(&Sha256::digest(data))
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}
