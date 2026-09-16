use anyhow::{Context, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::GameDataSource;

const COMMITS_API_URL: &str = "https://api.github.com/repos/DimbreathBot/AnimeGameData/commits";
const REPO_BASE_URL: &str = "https://raw.githubusercontent.com/DimbreathBot/AnimeGameData";
/// Fallback CDN used when raw.githubusercontent.com is unreachable (some networks/proxies).
const REPO_FALLBACK_URL: &str = "https://cdn.jsdelivr.net/gh/DimbreathBot/AnimeGameData";
const USER_AGENT: &str = "irminsul";

#[derive(Debug, Deserialize)]
struct GitHubCommitEntry {
    sha: String,
}

pub struct Dimbreath {
    client: reqwest::Client,
}

impl Dimbreath {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .gzip(true)
                .connect_timeout(std::time::Duration::from_secs(10))
                .user_agent(USER_AGENT)
                .build()?,
        })
    }
}

impl GameDataSource for Dimbreath {
    async fn get_latest_hash(&self) -> Result<String> {
        let commits = self
            .client
            .get(COMMITS_API_URL)
            .send()
            .await
            .context("Failed to fetch commits")?
            .json::<Vec<GitHubCommitEntry>>()
            .await
            .context("Failed to parse commits")?;

        Ok(commits[0].sha.clone())
    }

    async fn get_json_file<T: DeserializeOwned>(&self, git_ref: &str, path: &str) -> Result<T> {
        let mut last_err = None;
        for base in [REPO_BASE_URL, REPO_FALLBACK_URL] {
            let url = format!("{base}/{git_ref}/{path}");
            let request = async {
                self.client
                    .get(&url)
                    .send()
                    .await
                    .with_context(|| format!("Failed to send request for {url}"))?
                    .json::<T>()
                    .await
                    .with_context(|| format!("Failed to parse {url}"))
            };
            match request.await {
                Ok(value) => return Ok(value),
                Err(e) => {
                    eprintln!("{e} — trying fallback");
                    last_err = Some(e);
                }
            }
        }
        Err(last_err.unwrap())
    }
}
