use crate::config::BuildConfig;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

pub fn compile_sources(cfg: &BuildConfig, classpath: &[PathBuf], classes_out: &Path) -> Result<()> {
    for cp_entry in classpath {
        if !cp_entry.exists() {
            bail!("File classpath tidak ditemukan: {}", cp_entry.display());
        }
    }

    if classes_out.exists() {
        fs::remove_dir_all(classes_out)?;
    }
    fs::create_dir_all(classes_out)?;

    let mut kt_files = Vec::new();
    let mut java_files = Vec::new();

    for entry in WalkDir::new(&cfg.src_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.is_file() {
            match path.extension().and_then(|s| s.to_str()) {
                Some("kt") => kt_files.push(path.to_path_buf()),
                Some("java") => java_files.push(path.to_path_buf()),
                _ => {}
            }
        }
    }

    if kt_files.is_empty() && java_files.is_empty() {
        bail!("Tidak ada file .kt atau .java ditemukan di {}", cfg.src_dir);
    }

    let cp_str = classpath
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(":");

    if !kt_files.is_empty() {
        println!("  [Compile] Mengompilasi {} file Kotlin...", kt_files.len());
        let mut cmd = Command::new("kotlinc");
        cmd.arg("-no-stdlib")
            .arg("-cp")
            .arg(&cp_str)
            .arg("-jvm-target")
            .arg(if cfg.java_target == "8" {
                "1.8"
            } else {
                &cfg.java_target
            })
            .arg("-d")
            .arg(classes_out);

        for f in &kt_files {
            cmd.arg(f);
        }
        for f in &java_files {
            cmd.arg(f);
        }

        let status = cmd
            .status()
            .context("Gagal menjalankan 'kotlinc'. Pastikan kotlinc terpasang di PATH.")?;
        if !status.success() {
            bail!(
                "Kompilasi Kotlin gagal dengan exit code {:?}",
                status.code()
            );
        }
    }

    if !java_files.is_empty() {
        println!("  [Compile] Mengompilasi {} file Java...", java_files.len());
        let full_cp = format!("{}:{}", classes_out.display(), cp_str);
        let mut cmd = Command::new("javac");
        cmd.arg("-cp")
            .arg(&full_cp)
            .arg("-source")
            .arg(&cfg.java_target)
            .arg("-target")
            .arg(&cfg.java_target)
            .arg("-d")
            .arg(classes_out);

        for f in &java_files {
            cmd.arg(f);
        }

        let status = cmd
            .status()
            .context("Gagal menjalankan 'javac'. Pastikan JDK terpasang di PATH.")?;
        if !status.success() {
            bail!("Kompilasi Java gagal dengan exit code {:?}", status.code());
        }
    }

    Ok(())
}
