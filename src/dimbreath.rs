use anyhow::{Context, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::GameDataSource;

const COMMITS_API_URL: &str = "https://api.github.com/repos/DimbreathBot/AnimeGameData/commits";
const REPO_BASE_URL: &str = "https://raw.githubusercontent.com/DimbreathBot/AnimeGameData";
/// Fallbacks used when raw.githubusercontent.com is unreachable (proxy / CDN blocks).
const REPO_FALLBACK_URL: &str = "https://cdn.jsdelivr.net/gh/DimbreathBot/AnimeGameData";
const CONTENTS_API_URL: &str = "https://api.github.com/repos/DimbreathBot/AnimeGameData/contents";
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

    fn token() -> Option<String> {
        std::env::var("GITHUB_TOKEN")
            .or_else(|_| std::env::var("GH_TOKEN"))
            .ok()
            .filter(|t| !t.is_empty())
    }
}

impl GameDataSource for Dimbreath {
    async fn get_latest_hash(&self) -> Result<String> {
        let mut request = self.client.get(COMMITS_API_URL);
        if let Some(token) = Self::token() {
            request = request.bearer_auth(token);
        }

        let commits = request
            .send()
            .await
            .context("Failed to fetch commits")?
            .json::<Vec<GitHubCommitEntry>>()
            .await
            .context("Failed to parse commits")?;

        Ok(commits[0].sha.clone())
    }

    async fn get_json_file<T: DeserializeOwned>(&self, git_ref: &str, path: &str) -> Result<T> {
        // raw.githubusercontent.com first (canonical), then a CDN and finally the
        // GitHub contents API so builds also work behind restrictive proxies.
        let urls = [
            (format!("{REPO_BASE_URL}/{git_ref}/{path}"), None),
            (format!("{REPO_FALLBACK_URL}/{git_ref}/{path}"), None),
            (
                format!("{CONTENTS_API_URL}/{path}?ref={git_ref}"),
                Some("application/vnd.github.raw"),
            ),
        ];

        let mut last_err = None;
        for (url, accept) in urls {
            let request = async {
                let mut req = self.client.get(&url);
                if let Some(accept) = accept {
                    req = req.header(reqwest::header::ACCEPT, accept);
                }
                if let Some(token) = Self::token() {
                    req = req.bearer_auth(token);
                }
                req.send()
                    .await
                    .with_context(|| format!("Failed to send request for {url}"))?
                    .json::<T>()
                    .await
                    .with_context(|| format!("Failed to parse {url}"))
            };

            match request.await {
                Ok(value) => return Ok(value),
                Err(e) => {
                    eprintln!("{e} — trying next source");
                    last_err = Some(e);
                }
            }
        }
        Err(last_err.unwrap())
    }
}
