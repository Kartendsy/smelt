use crate::config::ModManifest;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

pub fn sync_ide_files(manifest: &ModManifest, classpath: &[PathBuf]) -> Result<()> {
    let project_name = &manifest.mod_info.name;
    let src_dir = &manifest.build.src_dir;

    // 1. Generate .project & .classpath untuk Zed (jdtls)
    let dot_project = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<projectDescription>
  <name>{project_name}</name>
  <buildSpec>
    <buildCommand>
      <name>org.eclipse.jdt.core.javabuilder</name>
    </buildCommand>
  </buildSpec>
  <natures>
    <nature>org.eclipse.jdt.core.javanature</nature>
  </natures>
</projectDescription>
"#
    );
    fs::write(".project", dot_project)?;

    let mut lib_entries = String::new();
    for jar in classpath {
        lib_entries.push_str(&format!(
            "  <classpathentry kind=\"lib\" path=\"{}\"/>\n",
            jar.display()
        ));
    }

    let dot_classpath = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<classpath>
  <classpathentry kind="src" path="{src_dir}"/>
  <classpathentry kind="con" path="org.eclipse.jdt.launching.JRE_CONTAINER"/>
{lib_entries}  <classpathentry kind="output" path="target/classes"/>
</classpath>
"#
    );
    fs::write(".classpath", dot_classpath)?;

    // 2. Jika bahasa Kotlin, generate pom.xml ringan untuk kotlin-language-server di Zed
    if manifest.build.language.eq_ignore_ascii_case("kotlin") {
        let mut deps_xml = String::new();
        for (idx, jar) in classpath.iter().enumerate() {
            deps_xml.push_str(&format!(
                r#"    <dependency>
      <groupId>wnibuild.local</groupId>
      <artifactId>dep-{idx}</artifactId>
      <version>1.0</version>
      <scope>system</scope>
      <systemPath>{}</systemPath>
    </dependency>
"#,
                jar.display()
            ));
        }

        let pom_xml = format!(
            r#"<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>org.wni</groupId>
  <artifactId>{}</artifactId>
  <version>{}</version>
  <dependencies>
{deps_xml}  </dependencies>
</project>
"#,
            manifest.mod_info.id, manifest.mod_info.version
        );
        fs::write("pom.xml", pom_xml)?;
    }

    Ok(())
}
