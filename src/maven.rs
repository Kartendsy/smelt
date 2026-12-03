use crate::setup::get_cache_root;
use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use std::collections::HashMap;
use std::fs;
use std::io::copy;
use std::path::PathBuf;

pub struct MavenResolver {
    cache_dir: PathBuf,
    repos: Vec<String>,
    client: Client,
}

impl MavenResolver {
    pub fn new(repos: Vec<String>) -> Result<Self> {
        let base = get_cache_root().join("maven");
        fs::create_dir_all(&base)?;

        Ok(Self {
            cache_dir: base,
            repos,
            client: Client::new(),
        })
    }

    pub fn resolve_all(&self, deps: &HashMap<String, String>) -> Result<Vec<PathBuf>> {
        let mut jars = Vec::new();
        for (coord, version) in deps {
            jars.push(self.resolve_one(coord, version)?);
        }
        Ok(jars)
    }

    pub fn resolve_one(&self, coord: &str, version: &str) -> Result<PathBuf> {
        let parts: Vec<&str> = coord.split(':').collect();
        if parts.len() != 2 {
            bail!(
                "The Maven coordinates must be in the ‘groupId:artifactId’ format; found: {}",
                coord
            );
        }

        let group_path = parts[0].replace('.', "/");
        let artifact = parts[1];
        let jar_name = format!("{}-{}.jar", artifact, version);
        let rel_path = format!("{}/{}/{}/{}", group_path, artifact, version, jar_name);

        let local_path = self.cache_dir.join(&rel_path);
        if local_path.exists() {
            return Ok(local_path);
        }

        if let Some(parent) = local_path.parent() {
            fs::create_dir_all(parent)?;
        }

        for repo in &self.repos {
            let url = format!("{}/{}", repo.trim_end_matches('/'), rel_path);
            println!("  [Download] {}", url);
            if let Ok(mut resp) = self.client.get(&url).send() {
                if resp.status().is_success() {
                    let mut out = fs::File::create(&local_path)
                        .with_context(|| format!("Failed to create the file {:?}", local_path))?;
                    copy(&mut resp, &mut out)?;
                    return Ok(local_path);
                }
            }
        }

        bail!(
            "Unable to find the artifact {}:{} in the entire repository",
            coord,
            version
        );
    }
}
