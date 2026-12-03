use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
pub struct ModManifest {
    pub mod_info: ModInfo,
    pub build: BuildConfig,
    #[serde(default)]
    pub repositories: Vec<String>,
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
    #[serde(default)]
    pub shade_dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_mc")]
    pub mc_version: String,
}

#[derive(Debug, Deserialize)]
pub struct BuildConfig {
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_java")]
    pub java_target: String,
    #[serde(default = "default_src")]
    pub src_dir: String,
    #[serde(default = "default_res")]
    pub res_dir: String,
    pub cleanroom_jar: Option<String>,
    #[serde(default = "default_true")]
    pub auto_remap: bool,
    pub srg_map: Option<String>,
}

fn default_mc() -> String {
    "1.12.2".into()
}
fn default_lang() -> String {
    "kotlin".into()
}
fn default_java() -> String {
    "8".into()
}
fn default_src() -> String {
    "src/main/kotlin".into()
}
fn default_res() -> String {
    "src/main/resources".into()
}
fn default_true() -> bool {
    true
}

impl ModManifest {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read the manifest {:?}", path))?;
        let mut manifest: ModManifest =
            toml::from_str(&raw).with_context(|| "The mod.toml format is invalid")?;

        if manifest.repositories.is_empty() {
            manifest.repositories = vec![
                "https://repo1.maven.org/maven2".into(),
                "https://maven.cleanroommc.com".into(),
            ];
        }
        Ok(manifest)
    }
}
