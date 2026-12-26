use serde::Deserialize;

use crate::crypto::{verify_ed25519_signature, SignatureStatus};
use crate::manifest::{UpdateError, UpdateManifest, UpdateResult};

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone)]
pub struct FetchedManifest {
    pub manifest: UpdateManifest,
    pub raw_bytes: Vec<u8>,
    pub signature_status: SignatureStatus,
    pub github_tag: String,
    pub github_body: String,
    pub github_url: String,
}

/// Async client fetching GitHub Releases metadata and individual update files over HTTPS.
pub struct GitHubUpdateClient {
    client: reqwest::Client,
    api_base: String,
    repo: String,
    public_key_b64: Option<String>,
    allow_unsigned: bool,
}

impl GitHubUpdateClient {
    pub fn new(
        app_version: &str,
        api_base: &str,
        repo: &str,
        public_key_b64: Option<String>,
        allow_unsigned: bool,
    ) -> UpdateResult<Self> {
        let client = reqwest::Client::builder()
            .user_agent(format!("NexShell/{}", app_version))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| UpdateError::Network(e.to_string()))?;
        Ok(Self {
            client,
            api_base: api_base.trim_end_matches('/').to_string(),
            repo: repo.to_string(),
            public_key_b64,
            allow_unsigned,
        })
    }

    pub async fn fetch_latest_manifest(&self) -> UpdateResult<FetchedManifest> {
        let url = format!("{}/repos/{}/releases/latest", self.api_base, self.repo);
        let resp = self
            .client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| {
                UpdateError::Network(format!("failed contacting GitHub Releases: {}", e))
            })?;

        if !resp.status().is_success() {
            return Err(UpdateError::Network(format!(
                "GitHub API returned HTTP {} for {}",
                resp.status(),
                url
            )));
        }

        let release: GitHubRelease = resp
            .json()
            .await
            .map_err(|e| UpdateError::Network(format!("invalid release JSON: {}", e)))?;

        let manifest_asset = release
            .assets
            .iter()
            .find(|a| a.name == "update-manifest.json")
            .ok_or_else(|| {
                UpdateError::General(format!(
                    "release {} does not publish update-manifest.json",
                    release.tag_name
                ))
            })?;

        let raw_bytes = self
            .download_bytes(&manifest_asset.browser_download_url)
            .await?;

        let sig_asset = release
            .assets
            .iter()
            .find(|a| a.name == "update-manifest.json.sig");

        let signature_status = match (&self.public_key_b64, sig_asset) {
            (Some(pk), Some(sa)) if !pk.trim().is_empty() => {
                let sig_bytes = self.download_bytes(&sa.browser_download_url).await?;
                let sig_str = String::from_utf8_lossy(&sig_bytes);
                verify_ed25519_signature(&raw_bytes, &sig_str, pk)?;
                SignatureStatus::Verified
            }
            (Some(pk), None) if !pk.trim().is_empty() && !self.allow_unsigned => {
                return Err(UpdateError::InvalidSignature(
                    "release manifest is missing required Ed25519 signature".into(),
                ));
            }
            (_, Some(sa)) => {
                // Signature present but no pinned key configured yet
                let _ = sa;
                SignatureStatus::UnsignedNotConfigured
            }
            _ => {
                if !self.allow_unsigned {
                    return Err(UpdateError::InvalidSignature(
                        "unsigned manifests are disallowed by configuration".into(),
                    ));
                }
                SignatureStatus::UnsignedNotConfigured
            }
        };

        let mut manifest: UpdateManifest = serde_json::from_slice(&raw_bytes)
            .map_err(|e| UpdateError::General(format!("invalid update-manifest.json: {}", e)))?;
        if manifest.release_notes.trim().is_empty() {
            manifest.release_notes = release.body.clone();
        }
        if manifest.release_url.trim().is_empty() {
            manifest.release_url = release.html_url.clone();
        }
        manifest.validate()?;

        Ok(FetchedManifest {
            manifest,
            raw_bytes,
            signature_status,
            github_tag: release.tag_name,
            github_body: release.body,
            github_url: release.html_url,
        })
    }

    pub async fn download_bytes(&self, url: &str) -> UpdateResult<Vec<u8>> {
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| UpdateError::Network(format!("download failed for {}: {}", url, e)))?;
        if !resp.status().is_success() {
            return Err(UpdateError::Network(format!(
                "HTTP {} downloading {}",
                resp.status(),
                url
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| UpdateError::Network(format!("failed reading body for {}: {}", url, e)))?;
        Ok(bytes.to_vec())
    }
}
