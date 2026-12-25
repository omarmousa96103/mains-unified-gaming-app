//! Where uploaded files live.
//!
//! - With R2 keys set: Cloudflare R2 (S3-compatible), signed with AWS Signature V4.
//! - Without: a folder on this machine (`UPLOAD_DIR`), served by the API at `/media/...`.
//!   Fine for testing and the first days of the beta; switch to R2 before many people upload.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use time::{macros::format_description, OffsetDateTime};

use crate::config::{Config, R2Config};

pub enum Storage {
    R2 { cfg: R2Settings, http: reqwest::Client },
    Local { dir: std::path::PathBuf, public_base: String },
}

pub struct R2Settings {
    account_id: String,
    access_key_id: String,
    secret_access_key: String,
    bucket: String,
    public_url: String,
}

impl From<&R2Config> for R2Settings {
    fn from(c: &R2Config) -> Self {
        Self {
            account_id: c.account_id.clone(),
            access_key_id: c.access_key_id.clone(),
            secret_access_key: c.secret_access_key.clone(),
            bucket: c.bucket.clone(),
            public_url: c.public_url.clone(),
        }
    }
}

impl Storage {
    pub fn from_config(config: &Config) -> Self {
        match &config.r2 {
            Some(r2) => {
                tracing::info!("uploads go to Cloudflare R2 bucket {}", r2.bucket);
                Storage::R2 { cfg: r2.into(), http: reqwest::Client::new() }
            }
            None => {
                tracing::info!("R2 not configured: uploads are saved in {}", config.upload_dir);
                Storage::Local {
                    dir: config.upload_dir.clone().into(),
                    public_base: format!("{}/media", config.public_api_url.trim_end_matches('/')),
                }
            }
        }
    }

    /// Saves a file and returns its public address.
    pub async fn put(&self, key: &str, content_type: &str, bytes: Vec<u8>) -> anyhow::Result<String> {
        match self {
            Storage::Local { dir, public_base } => {
                let path = dir.join(key);
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                tokio::fs::write(&path, bytes).await?;
                Ok(format!("{public_base}/{key}"))
            }
            Storage::R2 { cfg, http } => {
                let req = signed(cfg, http, reqwest::Method::PUT, key, Some(content_type), &bytes, OffsetDateTime::now_utc());
                let res = req.body(bytes).send().await?;
                anyhow::ensure!(res.status().is_success(), "R2 upload failed: {} {}", res.status(), res.text().await.unwrap_or_default());
                Ok(format!("{}/{key}", cfg.public_url))
            }
        }
    }

    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        match self {
            Storage::Local { dir, .. } => {
                let _ = tokio::fs::remove_file(dir.join(key)).await; // already gone is fine
                Ok(())
            }
            Storage::R2 { cfg, http } => {
                let res = signed(cfg, http, reqwest::Method::DELETE, key, None, &[], OffsetDateTime::now_utc()).send().await?;
                anyhow::ensure!(res.status().is_success() || res.status() == 404, "R2 delete failed: {}", res.status());
                Ok(())
            }
        }
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Storage::Local { .. })
    }
}

type HmacSha256 = Hmac<Sha256>;

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut m = HmacSha256::new_from_slice(key).expect("any key length works");
    m.update(data.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// AWS Signature V4 signing key.
pub fn signing_key(secret: &str, date: &str, region: &str, service: &str) -> Vec<u8> {
    let k_date = hmac(format!("AWS4{secret}").as_bytes(), date);
    let k_region = hmac(&k_date, region);
    let k_service = hmac(&k_region, service);
    hmac(&k_service, "aws4_request")
}

/// Builds a signed request to R2 (region "auto", service "s3").
fn signed(
    cfg: &R2Settings,
    http: &reqwest::Client,
    method: reqwest::Method,
    key: &str,
    content_type: Option<&str>,
    body: &[u8],
    now: OffsetDateTime,
) -> reqwest::RequestBuilder {
    let host = format!("{}.r2.cloudflarestorage.com", cfg.account_id);
    // Keys are made of [a-z0-9/-.] only, so they need no extra escaping.
    let uri = format!("/{}/{}", cfg.bucket, key);
    let amz_date = now.format(format_description!("[year][month][day]T[hour][minute][second]Z")).expect("date");
    let date = &amz_date[..8];
    let payload_hash = hex::encode(Sha256::digest(body));

    let mut headers: Vec<(&str, String)> = vec![("host", host.clone()), ("x-amz-content-sha256", payload_hash.clone()), ("x-amz-date", amz_date.clone())];
    if let Some(ct) = content_type {
        headers.push(("content-type", ct.to_string()));
    }
    headers.sort_by(|a, b| a.0.cmp(b.0));
    let canonical_headers: String = headers.iter().map(|(k, v)| format!("{k}:{}\n", v.trim())).collect();
    let signed_headers = headers.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(";");
    let canonical = format!("{}\n{uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}", method.as_str());
    let scope = format!("{date}/auto/s3/aws4_request");
    let to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}", hex::encode(Sha256::digest(canonical.as_bytes())));
    let signature = hex::encode(hmac(&signing_key(&cfg.secret_access_key, date, "auto", "s3"), &to_sign));
    let auth = format!("AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}", cfg.access_key_id);

    let mut req = http.request(method, format!("https://{host}{uri}")).header("authorization", auth);
    for (k, v) in headers {
        if k != "host" {
            req = req.header(k, v);
        }
    }
    req
}

#[cfg(test)]
mod tests {
    use super::signing_key;

    /// The example from AWS's Signature V4 documentation.
    #[test]
    fn signing_key_matches_aws_example() {
        let key = signing_key("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", "20120215", "us-east-1", "iam");
        assert_eq!(hex::encode(key), "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d");
    }
}
