use crate::config::ModManifest;
use crate::setup::SetupPaths;
use anyhow::{bail, Context, Result};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub fn build_fat_jar(
    manifest: &ModManifest,
    classes_dir: &Path,
    shade_jars: &[PathBuf],
    output_jar: &Path,
) -> Result<()> {
    if let Some(parent) = output_jar.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(output_jar)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut added_entries = HashSet::new();

    add_directory_to_zip(&mut zip, classes_dir, &mut added_entries, options)?;

    let res_path = Path::new(&manifest.build.res_dir);
    if res_path.exists() {
        add_directory_to_zip(&mut zip, res_path, &mut added_entries, options)?;
    }

    for jar_path in shade_jars {
        println!(
            "  [Shade] Menggabungkan {:?}",
            jar_path.file_name().unwrap()
        );
        let jar_file = File::open(jar_path)?;
        let mut archive = ZipArchive::new(jar_file)?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_string();

            if entry.is_dir()
                || name.ends_with(".SF")
                || name.ends_with(".DSA")
                || name.ends_with(".RSA")
                || name == "META-INF/MANIFEST.MF"
                || !added_entries.insert(name.clone())
            {
                continue;
            }

            zip.start_file(&name, options)?;
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            zip.write_all(&buf)?;
        }
    }

    zip.finish()?;
    Ok(())
}

fn add_directory_to_zip(
    zip: &mut ZipWriter<File>,
    base_dir: &Path,
    added: &mut HashSet<String>,
    options: SimpleFileOptions,
) -> Result<()> {
    for entry in WalkDir::new(base_dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() {
            let rel = path.strip_prefix(base_dir)?;
            let name = rel.to_string_lossy().replace('\\', "/");
            if added.insert(name.clone()) {
                zip.start_file(&name, options)?;
                let data = fs::read(path)?;
                zip.write_all(&data)?;
            }
        }
    }
    Ok(())
}

pub fn remap_to_srg(
    manifest: &ModManifest,
    setup_paths: &SetupPaths,
    dev_jar: &Path,
    final_jar: &Path,
    mod_classpath: &[PathBuf],
) -> Result<()> {
    if !manifest.build.auto_remap {
        println!("  [Remap] auto_remap = false. Menyalin dev JAR...");
        fs::copy(dev_jar, final_jar)?;
        return Ok(());
    }

    let srg_path = manifest
        .build
        .srg_map
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| setup_paths.srg_map.clone());

    if !srg_path.exists() {
        bail!(
            "File mapping tidak ditemukan di {:?}. Jalankan 'wnibuild setup'.",
            srg_path
        );
    }

    println!("  [Remap] Melakukan remapping MCP -> SRG via SpecialSource...");

    let mut full_cp = setup_paths.specialsource_cp.clone();
    full_cp.extend_from_slice(mod_classpath);

    let cp_str = full_cp
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(":");

    let status = Command::new("java")
        .arg("-cp")
        .arg(&cp_str)
        .arg("net.md_5.specialsource.SpecialSource")
        .arg("--in-jar")
        .arg(dev_jar)
        .arg("--out-jar")
        .arg(final_jar)
        .arg("--srg-in")
        .arg(&srg_path)
        .status()
        .context("Gagal menjalankan SpecialSource")?;

    if !status.success() {
        bail!("Remapping SpecialSource gagal!");
    }
    Ok(())
}
