use crate::maven::MavenResolver;
use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{copy, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub struct SetupPaths {
    pub specialsource_cp: Vec<PathBuf>,
    pub srg_map: PathBuf,
    pub cleanroom_deobf_jar: PathBuf,
}

pub fn get_cache_root() -> PathBuf {
    let base = dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".cache"));
    let smelt_cache = base.join("smelt");
    let legacy_cache = base.join("wnibuild");

    // Migrasi otomatis cache lama (wnibuild -> smelt) agar tidak download ulang
    if !smelt_cache.exists() && legacy_cache.exists() {
        let _ = fs::rename(&legacy_cache, &smelt_cache);
    }

    smelt_cache
}

pub fn run_setup(repos: Vec<String>) -> Result<SetupPaths> {
    let cache_root = get_cache_root();
    let mappings_dir = cache_root.join("mappings");
    fs::create_dir_all(&mappings_dir)?;

    let resolver = MavenResolver::new(repos)?;

    println!("==> [1/3] Setting Up SpecialSource and Dependencies...");
    let ss_deps = [
        ("net.md-5:SpecialSource", "1.11.4"),
        ("net.sf.jopt-simple:jopt-simple", "5.0.4"),
        ("org.ow2.asm:asm", "9.7"),
        ("org.ow2.asm:asm-commons", "9.7"),
        ("org.ow2.asm:asm-tree", "9.7"),
        ("com.google.guava:guava", "33.3.1-jre"),
    ];
    let mut specialsource_cp = Vec::new();
    for (coord, ver) in ss_deps {
        specialsource_cp.push(resolver.resolve_one(coord, ver)?);
    }

    println!("==> [2/3] Setting Up Mappings (MCP stable_39)...");
    let mcp_srg = mappings_dir.join("mcp-srg.srg");
    let obf_mcp = mappings_dir.join("obf-mcp.srg");
    if !mcp_srg.exists() || !obf_mcp.exists() {
        prepare_mappings(&mappings_dir, &mcp_srg, &obf_mcp)?;
    }

    println!("==> [3/3] Menyiapkan cleanroom-deobf-1.12.2.jar...");
    let deobf_jar = cache_root.join("cleanroom-deobf-1.12.2.jar");
    if !deobf_jar.exists() {
        build_cleanroom_deobf(&cache_root, &specialsource_cp, &obf_mcp, &deobf_jar)?;
    }

    println!(
        "  [OK] All components are ready at: {}",
        cache_root.display()
    );
    Ok(SetupPaths {
        specialsource_cp,
        srg_map: mcp_srg,
        cleanroom_deobf_jar: deobf_jar,
    })
}

fn prepare_mappings(mappings_dir: &Path, mcp_srg_out: &Path, obf_mcp_out: &Path) -> Result<()> {
    let stable_zip = mappings_dir.join("mcp_stable-39-1.12.zip");
    if !stable_zip.exists() {
        download_first_available(
            &[
                "https://maven.minecraftforge.net/de/oceanlabs/mcp/mcp_stable/39-1.12/mcp_stable-39-1.12.zip",
                "https://maven.cleanroommc.com/de/oceanlabs/mcp/mcp_stable/39-1.12/mcp_stable-39-1.12.zip",
            ],
            &stable_zip,
        )?;
    }

    let config_zip = mappings_dir.join("mcp_config-1.12.2.zip");
    if !config_zip.exists() {
        download_first_available(
            &[
                "https://maven.minecraftforge.net/de/oceanlabs/mcp/mcp_config/1.12.2-20200226.224830/mcp_config-1.12.2-20200226.224830.zip",
                "https://maven.cleanroommc.com/de/oceanlabs/mcp/mcp_config/1.12.2-20200226.224830/mcp_config-1.12.2-20200226.224830.zip",
            ],
            &config_zip,
        )?;
    }

    let mut methods_map = HashMap::new();
    let mut fields_map = HashMap::new();
    let mut archive = ZipArchive::new(File::open(&stable_zip)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if name == "methods.csv" || name == "fields.csv" {
            for (idx, line) in BufReader::new(&mut entry).lines().enumerate() {
                let line = line?;
                if idx == 0 {
                    continue;
                }
                let cols: Vec<&str> = line.split(',').collect();
                if cols.len() >= 2 {
                    if name == "methods.csv" {
                        methods_map.insert(cols[0].to_string(), cols[1].to_string());
                    } else {
                        fields_map.insert(cols[0].to_string(), cols[1].to_string());
                    }
                }
            }
        }
    }

    let mut cfg_archive = ZipArchive::new(File::open(&config_zip)?)?;
    let mut tsrg = cfg_archive.by_name("config/joined.tsrg")?;
    let mut out_mcp_srg = File::create(mcp_srg_out)?;
    let mut out_obf_mcp = File::create(obf_mcp_out)?;

    let mut obf_cls = String::new();
    let mut srg_cls = String::new();

    for line in BufReader::new(&mut tsrg).lines() {
        let line = line?;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !line.starts_with('\t') {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 2 {
                obf_cls = p[0].to_string();
                srg_cls = p[1].to_string();
                writeln!(out_mcp_srg, "CL: {} {}", srg_cls, srg_cls)?;
                writeln!(out_obf_mcp, "CL: {} {}", obf_cls, srg_cls)?;
            }
        } else {
            let p: Vec<&str> = line.trim().split_whitespace().collect();
            if p.len() == 2 {
                let mcp_f = fields_map.get(p[1]).map(|s| s.as_str()).unwrap_or(p[1]);
                writeln!(
                    out_mcp_srg,
                    "FD: {}/{} {}/{}",
                    srg_cls, mcp_f, srg_cls, p[1]
                )?;
                writeln!(
                    out_obf_mcp,
                    "FD: {}/{} {}/{}",
                    obf_cls, p[0], srg_cls, mcp_f
                )?;
            } else if p.len() == 3 {
                let mcp_m = methods_map.get(p[2]).map(|s| s.as_str()).unwrap_or(p[2]);
                writeln!(
                    out_mcp_srg,
                    "MD: {}/{} {} {}/{} {}",
                    srg_cls, mcp_m, p[1], srg_cls, p[2], p[1]
                )?;
                writeln!(
                    out_obf_mcp,
                    "MD: {}/{} {} {}/{} {}",
                    obf_cls, p[0], p[1], srg_cls, mcp_m, p[1]
                )?;
            }
        }
    }
    Ok(())
}

fn build_cleanroom_deobf(
    cache_root: &Path,
    ss_cp: &[PathBuf],
    obf_mcp: &Path,
    out_jar: &Path,
) -> Result<()> {
    let raw_client = cache_root.join("minecraft-1.12.2-client.jar");
    if !raw_client.exists() {
        if let Some(local_mc) = find_local_minecraft_jar() {
            println!(
                "  [Cache] Copying Minecraft 1.12.2 from the launcher: {}",
                local_mc.display()
            );
            fs::copy(local_mc, &raw_client)?;
        } else {
            let urls = [
                "https://piston-data.mojang.com/v1/objects/0f275bc1547d01fa5f56ba34bdc87d981ee12daf/client.jar",
                "https://launcher.mojang.com/v1/objects/0f275bc1547d01fa5f56ba34bdc87d981ee12daf/client.jar",
            ];
            download_first_available(&urls, &raw_client)?;
        }
    }

    let deobf_mc = cache_root.join("minecraft-1.12.2-mcp.jar");
    let cp_str = ss_cp
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(":");

    println!("  [Deobf] Deobfuscate Minecraft 1.12.2 client.jar...");
    let status = Command::new("java")
        .arg("-cp")
        .arg(&cp_str)
        .arg("net.md_5.specialsource.SpecialSource")
        .arg("--in-jar")
        .arg(&raw_client)
        .arg("--out-jar")
        .arg(&deobf_mc)
        .arg("--srg-in")
        .arg(obf_mcp)
        .status()
        .context("Failed to run SpecialSource for client.jar")?;

    if !status.success() {
        bail!("Failed to deobfuscate client.jar!");
    }

    let cleanroom_raw = cache_root.join("cleanroom-0.7.14-alpha-universal.jar");
    let has_cleanroom = if cleanroom_raw.exists() {
        true
    } else {
        download_first_available(
            &["https://maven.cleanroommc.com/com/cleanroommc/cleanroom/0.7.14-alpha/cleanroom-0.7.14-alpha-universal.jar"],
            &cleanroom_raw,
        )
        .is_ok()
    };

    let mut zip = ZipWriter::new(File::create(out_jar)?);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut seen = HashSet::new();

    if has_cleanroom {
        println!("  [Merge] Combining Cleanroom and Minecraft Classes...");
        merge_jar_entries(&cleanroom_raw, &mut zip, &mut seen, opts)?;
    }
    merge_jar_entries(&deobf_mc, &mut zip, &mut seen, opts)?;
    zip.finish()?;

    Ok(())
}

fn find_local_minecraft_jar() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let share_dir = home.join(".local").join("share");
    if !share_dir.exists() {
        return None;
    }
    for entry in walkdir::WalkDir::new(share_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            let name = entry.file_name().to_string_lossy();
            if name == "client-1.12.2.jar" || name == "1.12.2.jar" {
                return Some(entry.into_path());
            }
        }
    }
    None
}

fn merge_jar_entries(
    src_jar: &Path,
    zip: &mut ZipWriter<File>,
    seen: &mut HashSet<String>,
    opts: SimpleFileOptions,
) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(src_jar)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if entry.is_dir()
            || name.ends_with(".SF")
            || name.ends_with(".DSA")
            || !seen.insert(name.clone())
        {
            continue;
        }
        zip.start_file(&name, opts)?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        zip.write_all(&buf)?;
    }
    Ok(())
}

fn download_first_available(urls: &[&str], dest: &Path) -> Result<()> {
    let client = Client::new();
    for url in urls {
        println!("  [Download] {}", url);
        if let Ok(mut resp) = client.get(*url).send() {
            if resp.status().is_success() {
                let mut out = File::create(dest)?;
                copy(&mut resp, &mut out)?;
                return Ok(());
            }
        }
    }
    bail!("Failed to download from all URLs: {:?}", urls);
}
