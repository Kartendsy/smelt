mod bundler;
mod compiler;
mod config;
mod ide;
mod init;
mod maven;
mod setup;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "smelt",
    about = "A lightweight Rust-based build tool for Minecraft 1.12.2"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Membuat proyek mod Minecraft 1.12.2 baru
    Init {
        /// Nama proyek / folder mod
        name: String,
        /// Bahasa pemrograman ("java" atau "kotlin")
        #[arg(long, default_value = "kotlin")]
        lang: String,
        /// Custom modid (opsional, default dari nama proyek)
        #[arg(long)]
        modid: Option<String>,
        /// Custom package (opsional, default org.wni.<modid>)
        #[arg(long)]
        package: Option<String>,
    },
    /// Menyiapkan SpecialSource, MCP mappings, dan cleanroom-deobf-1.12.2.jar
    Setup,
    /// Men-generate .project, .classpath, dan pom.xml untuk autocomplete Zed Editor
    Ide,
    /// Mengompilasi, shading, dan me-remap mod berdasarkan mod.toml
    Build,
    /// Menghapus direktori target/
    Clean,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init {
            name,
            lang,
            modid,
            package,
        } => {
            init::init_project(&name, &lang, modid.as_deref(), package.as_deref())?;
        }
        Commands::Setup => {
            let repos = vec![
                "https://repo1.maven.org/maven2".into(),
                "https://maven.cleanroommc.com".into(),
            ];
            setup::run_setup(repos)?;
            println!("Setup complete!");
        }
        Commands::Ide => {
            let manifest = config::ModManifest::load(Path::new("mod.toml"))?;
            let full_classpath = resolve_full_classpath(&manifest)?;
            ide::sync_ide_files(&manifest, &full_classpath)?;
            println!(
                "File IDE (.project, .classpath{}) Successfully updated for Zed!",
                if manifest.build.language.eq_ignore_ascii_case("kotlin") {
                    ", pom.xml"
                } else {
                    ""
                }
            );
        }
        Commands::Clean => {
            let target = Path::new("target");
            if target.exists() {
                fs::remove_dir_all(target)?;
                println!("The target/ directory has been cleared.");
            }
        }
        Commands::Build => {
            let start = Instant::now();
            let manifest = config::ModManifest::load(Path::new("mod.toml"))?;
            println!(
                "Smelting {} v{}...",
                manifest.mod_info.name, manifest.mod_info.version
            );

            let setup_paths = setup::run_setup(manifest.repositories.clone())?;
            let resolver = maven::MavenResolver::new(manifest.repositories.clone())?;

            let compile_deps = resolver.resolve_all(&manifest.dependencies)?;
            let shade_deps = resolver.resolve_all(&manifest.shade_dependencies)?;

            let cleanroom_path = manifest
                .build
                .cleanroom_jar
                .as_ref()
                .map(PathBuf::from)
                .unwrap_or_else(|| setup_paths.cleanroom_deobf_jar.clone());

            let mut full_classpath = vec![cleanroom_path];
            full_classpath.extend(compile_deps);
            full_classpath.extend(shade_deps.clone());

            ide::sync_ide_files(&manifest, &full_classpath)?;

            let classes_dir = Path::new("target/classes");
            compiler::compile_sources(&manifest.build, &full_classpath, classes_dir)?;

            let dev_jar = PathBuf::from(format!(
                "target/{}-{}-dev.jar",
                manifest.mod_info.id, manifest.mod_info.version
            ));
            let final_jar = PathBuf::from(format!(
                "target/{}-{}.jar",
                manifest.mod_info.id, manifest.mod_info.version
            ));

            bundler::build_fat_jar(&manifest, classes_dir, &shade_deps, &dev_jar)?;
            bundler::remap_to_srg(
                &manifest,
                &setup_paths,
                &dev_jar,
                &final_jar,
                &full_classpath,
            )?;

            println!(
                "Completed in {:.2?} -> {}",
                start.elapsed(),
                final_jar.display()
            );
        }
    }

    Ok(())
}

fn resolve_full_classpath(manifest: &config::ModManifest) -> Result<Vec<PathBuf>> {
    let setup_paths = setup::run_setup(manifest.repositories.clone())?;
    let resolver = maven::MavenResolver::new(manifest.repositories.clone())?;

    let compile_deps = resolver.resolve_all(&manifest.dependencies)?;
    let shade_deps = resolver.resolve_all(&manifest.shade_dependencies)?;

    let cleanroom_path = manifest
        .build
        .cleanroom_jar
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| setup_paths.cleanroom_deobf_jar.clone());

    let mut full_classpath = vec![cleanroom_path];
    full_classpath.extend(compile_deps);
    full_classpath.extend(shade_deps);
    Ok(full_classpath)
}
