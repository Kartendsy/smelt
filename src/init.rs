use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

pub fn init_project(
    name: &str,
    lang: &str,
    mod_id_opt: Option<&str>,
    package_opt: Option<&str>,
) -> Result<()> {
    let lang_lower = lang.to_lowercase();
    if lang_lower != "java" && lang_lower != "kotlin" {
        bail!(
            "Unsupported language: ‘{}’. Use ‘java’ or ‘kotlin’.",
            lang
        );
    }

    let mod_id = mod_id_opt
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| sanitize_mod_id(name));

    let package_name = package_opt
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("org.wni.{}", mod_id));

    let class_name = to_pascal_case(&mod_id);
    let project_dir = Path::new(name);

    if project_dir.exists() {
        bail!("The ‘{}’ directory already exists!", project_dir.display());
    }

    let pkg_path = package_name.replace('.', "/");
    let src_root = if lang_lower == "kotlin" {
        format!("src/main/kotlin/{}", pkg_path)
    } else {
        format!("src/main/java/{}", pkg_path)
    };

    fs::create_dir_all(project_dir.join(&src_root))?;
    fs::create_dir_all(project_dir.join("src/main/resources"))?;

    // 1. Tulis mod.toml
    let mod_toml = generate_mod_toml(&mod_id, name, &lang_lower);
    fs::write(project_dir.join("mod.toml"), mod_toml)
        .context("Failed to write the main mod.toml file")?;

    // 2. Tulis src/main/resources/mcmod.info
    let mcmod_info = generate_mcmod_info(&mod_id, name);
    fs::write(
        project_dir.join("src/main/resources/mcmod.info"),
        mcmod_info,
    )
    .context("Gagal menulis mcmod.info")?;

    // 3. Tulis kelas utama @Mod (Java atau Kotlin)
    if lang_lower == "kotlin" {
        let kt_code = generate_kotlin_mod(&package_name, &class_name, &mod_id, name);
        let file_path = project_dir.join(format!("{}/{}.kt", src_root, class_name));
        fs::write(file_path, kt_code).context("Failed to write the main .kt file")?;
    } else {
        let java_code = generate_java_mod(&package_name, &class_name, &mod_id, name);
        let file_path = project_dir.join(format!("{}/{}.java", src_root, class_name));
        fs::write(file_path, java_code).context("Failed to write the main .java file")?;
    }

    // 4. Tambahkan .gitignore standar
    fs::write(
        project_dir.join(".gitignore"),
        "target/\n.project\n.classpath\npom.xml\n*.iml\n.idea/\n",
    )?;

    println!(
        "The ‘{}’ ({}) mod project has been successfully created!",
        name, lang_lower
    );
    println!("  cd {}", name);
    println!("  smelt build");
    Ok(())
}

fn sanitize_mod_id(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn to_pascal_case(mod_id: &str) -> String {
    let mut chars = mod_id.chars();
    match chars.next() {
        None => "MainMod".to_string(),
        Some(first) => format!("{}{}Mod", first.to_uppercase(), chars.as_str()),
    }
}

fn generate_mod_toml(mod_id: &str, name: &str, lang: &str) -> String {
    let src_dir = if lang == "kotlin" {
        "src/main/kotlin"
    } else {
        "src/main/java"
    };

    let shade_section = if lang == "kotlin" {
        r#"
[shade_dependencies]
"org.jetbrains.kotlin:kotlin-stdlib" = "2.0.21"
"#
    } else {
        ""
    };

    format!(
        r#"[mod_info]
id = "{mod_id}"
name = "{name}"
version = "1.0.0"
mc_version = "1.12.2"

[build]
language = "{lang}"
java_target = "8"
src_dir = "{src_dir}"
res_dir = "src/main/resources"
auto_remap = true
{shade_section}"#
    )
}

fn generate_mcmod_info(mod_id: &str, name: &str) -> String {
    format!(
        r#"[
  {{
    "modid": "{mod_id}",
    "name": "{name}",
    "description": "Minecraft 1.12.2 mod built with wnibuild",
    "version": "1.0.0",
    "mcversion": "1.12.2",
    "authorList": ["Kartendsy"]
  }}
]
"#
    )
}

fn generate_kotlin_mod(pkg: &str, cls: &str, mod_id: &str, name: &str) -> String {
    format!(
        r#"package {pkg}

import net.minecraftforge.fml.common.Mod
import net.minecraftforge.fml.common.event.FMLInitializationEvent
import net.minecraftforge.fml.common.event.FMLPreInitializationEvent

@Mod(
    modid = "{mod_id}",
    name = "{name}",
    version = "1.0.0",
    acceptedMinecraftVersions = "[1.12.2]"
)
class {cls} {{
    @Mod.EventHandler
    fun preInit(event: FMLPreInitializationEvent) {{
        println("[{name}] Pre-Initialization")
    }}

    @Mod.EventHandler
    fun init(event: FMLInitializationEvent) {{
        println("[{name}] Initialization")
    }}
}}
"#
    )
}

fn generate_java_mod(pkg: &str, cls: &str, mod_id: &str, name: &str) -> String {
    format!(
        r#"package {pkg};

import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.common.event.FMLInitializationEvent;
import net.minecraftforge.fml.common.event.FMLPreInitializationEvent;

@Mod(
    modid = "{mod_id}",
    name = "{name}",
    version = "1.0.0",
    acceptedMinecraftVersions = "[1.12.2]"
)
public class {cls} {{
    @Mod.EventHandler
    public void preInit(FMLPreInitializationEvent event) {{
        System.out.println("[{name}] Pre-Initialization");
    }}

    @Mod.EventHandler
    public void init(FMLInitializationEvent event) {{
        System.out.println("[{name}] Initialization");
    }}
}}
"#
    )
}
