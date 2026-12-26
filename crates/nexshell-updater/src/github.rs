use serde::Deserialize;

use crate::crypto::{verify_ed25519_signature, SignatureStatus};
use crate::manifest::{validate_url_syntax, UpdateError, UpdateManifest, UpdateResult};
use crate::UpdaterConfig;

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
    require_https: bool,
}

impl GitHubUpdateClient {
    pub fn new(
        app_version: &str,
        api_base: &str,
        repo: &str,
        public_key_b64: Option<String>,
        allow_unsigned: bool,
    ) -> UpdateResult<Self> {
        Self::with_transport(
            app_version,
            api_base,
            repo,
            public_key_b64,
            allow_unsigned,
            !allow_unsigned,
        )
    }

    pub fn from_config(app_version: &str, cfg: &UpdaterConfig) -> UpdateResult<Self> {
        Self::with_transport(
            app_version,
            &cfg.api_base,
            &cfg.repo,
            cfg.public_key_b64.clone(),
            cfg.allow_unsigned,
            cfg.require_https,
        )
    }

    pub fn with_transport(
        app_version: &str,
        api_base: &str,
        repo: &str,
        public_key_b64: Option<String>,
        allow_unsigned: bool,
        require_https: bool,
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
            require_https,
        })
    }

    pub fn allows_unsigned(&self) -> bool {
        self.allow_unsigned
    }

    fn check_url(&self, url: &str) -> UpdateResult<()> {
        validate_url_syntax(url)?;
        if self.require_https {
            if !url.starts_with("https://") {
                return Err(UpdateError::UnsafeUrl {
                    url: url.into(),
                    reason: "HTTPS is mandatory for production updates".into(),
                });
            }
        } else if !url.starts_with("https://")
            && !url.starts_with("http://127.0.0.1")
            && !url.starts_with("http://localhost")
        {
            return Err(UpdateError::UnsafeUrl {
                url: url.into(),
                reason: "plain HTTP is permitted only on loopback test hosts".into(),
            });
        }
        Ok(())
    }

    pub async fn fetch_latest_manifest(&self) -> UpdateResult<FetchedManifest> {
        let url = format!("{}/repos/{}/releases/latest", self.api_base, self.repo);
        self.check_url(&url)?;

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

        let preferred_manifest_name = if cfg!(target_os = "linux") {
            "update-manifest-linux-x64.json"
        } else {
            "update-manifest.json"
        };
        let manifest_asset = release
            .assets
            .iter()
            .find(|a| a.name == preferred_manifest_name)
            .or_else(|| {
                release
                    .assets
                    .iter()
                    .find(|a| a.name == "update-manifest.json")
            })
            .ok_or_else(|| {
                UpdateError::General(format!(
                    "release {} does not publish {} or update-manifest.json",
                    release.tag_name, preferred_manifest_name
                ))
            })?;

        let raw_bytes = self
            .download_bytes(&manifest_asset.browser_download_url)
            .await?;

        let expected_sig_name = format!("{}.sig", manifest_asset.name);
        let sig_asset = release.assets.iter().find(|a| a.name == expected_sig_name);

        let configured_key = self
            .public_key_b64
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        // Mandatory Ed25519 signature verification BEFORE parsing untrusted manifest JSON.
        let signature_status = match (configured_key, sig_asset) {
            (Some(pk), Some(sa)) => {
                let sig_bytes = self.download_bytes(&sa.browser_download_url).await?;
                let sig_str = String::from_utf8_lossy(&sig_bytes);
                verify_ed25519_signature(&raw_bytes, &sig_str, pk)?;
                SignatureStatus::Verified
            }
            (Some(_), None) if !self.allow_unsigned => {
                return Err(UpdateError::InvalidSignature(
                    "release manifest is missing required Ed25519 signature (update-manifest.json.sig)"
                        .into(),
                ));
            }
            (None, _) if !self.allow_unsigned => {
                return Err(UpdateError::InvalidSignature(
                    "no trusted Ed25519 public key is configured for mandatory verification".into(),
                ));
            }
            (Some(_), None) | (None, _) => SignatureStatus::UnsignedNotConfigured,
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
        for entry in &manifest.files {
            self.check_url(&entry.download_url)?;
        }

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
        self.check_url(url)?;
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
