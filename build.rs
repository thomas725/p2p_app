// https://docs.rs/diesel_migrations/latest/diesel_migrations/macro.embed_migrations.html
// Due to limitations in rusts proc-macro API there is currently no way to signal that a
// specific proc macro should be rerun if some external file changes/is added. This implies
// that embed_migrations! cannot regenerate the list of embedded migrations if only the
// migrations are changed. This limitation can be solved by adding a custom build.rs file
// to your crate, such that the crate is rebuild if the migration directory changes.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=src/generated/schema.rs");

    if let Err(e) = parse_schema_rs() {
        eprintln!("parse_schema_rs error: {e}");
        return Err(e);
    }

    configure_tox_feature()?;

    Ok(())
}

fn parse_schema_rs() -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;
    use std::fs;
    use std::path::Path;

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let schema_path = Path::new(&manifest_dir).join("src/generated/schema.rs");
    let schema_content = fs::read_to_string(&schema_path)?;

    let mut entries: Vec<(String, String, String)> = Vec::new();
    let mut lines: Vec<&str> = schema_content.lines().collect();
    lines.push("");

    let mut i = 0usize;
    let mut table_name = String::new();
    while i < lines.len() {
        let line = lines.get(i).map_or("", |l| l.trim());

        if line.starts_with("diesel::table!") {
            table_name.clear();
            i = i.saturating_add(1);
            while i < lines.len() {
                let inner_line = lines.get(i).map_or("", |l| l.trim());
                if inner_line.contains("(id)") {
                    let part = inner_line.split('(').next().unwrap_or("");
                    table_name = part.trim().to_string();
                    break;
                }
                i = i.saturating_add(1);
            }
        }

        if !table_name.is_empty() && line.contains("->") {
            let parts: Vec<&str> = line.split("->").collect();
            if parts.len() == 2 {
                let col_name = parts.first().map_or("", |s| s.trim());
                let type_part = parts.get(1).map_or("", |s| s.trim().trim_end_matches(','));
                let sql_type = map_sql_type(type_part);
                let tn = table_name.clone();
                entries.push((tn, col_name.to_string(), sql_type.to_string()));
            }
        }

        if line == "}" && !table_name.is_empty() {
            table_name.clear();
        }

        i = i.saturating_add(1);
    }

    entries.sort_by(|a, b| {
        let t = a.0.cmp(&b.0);
        if t == std::cmp::Ordering::Equal {
            a.1.cmp(&b.1)
        } else {
            t
        }
    });

    let src_dir = Path::new(&manifest_dir).join("src");
    let dest_path = src_dir.join("generated/columns.rs");
    let header = concat!(
        "//! Auto-generated column constants from the Diesel schema. Do not edit.\n",
        "\n",
        "#![allow(missing_docs)]\n",
        "\n",
        "#[doc(hidden)]\n",
        "pub const SCHEMA_ENTRIES: &[(&str, &str, &str)] = &[\n",
    );
    let mut output = String::from(header);
    for entry in &entries {
        let escaped_table = entry.0.replace('"', "\\\"");
        let escaped_col = entry.1.replace('"', "\\\"");
        let escaped_type = entry.2.replace('"', "\\\"");
        let _ = writeln!(
            output,
            "    (\"{escaped_table}\", \"{escaped_col}\", \"{escaped_type}\"),"
        );
    }
    output.push_str("];\n");

    fs::write(dest_path, output)?;

    Ok(())
}

fn map_sql_type(diesel_type: &str) -> &'static str {
    let inner = diesel_type
        .strip_prefix("Nullable<")
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(diesel_type);
    match inner {
        "Integer" | "Bool" => "INTEGER",
        "Timestamp" => "TIMESTAMP",
        "Binary" => "BLOB",
        "Double" => "DOUBLE",
        _ => "TEXT",
    }
}

fn configure_tox_feature() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("CARGO_FEATURE_TOX").is_none() {
        return Ok(());
    }
    println!("cargo:rerun-if-env-changed=TOXCORE_LIB_DIR");
    println!("cargo:rerun-if-env-changed=TOXCORE_INCLUDE_DIR");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");

    if let Some(lib_dir) = std::env::var_os("TOXCORE_LIB_DIR") {
        println!(
            "cargo:rustc-link-search=native={}",
            lib_dir.to_string_lossy()
        );
        println!("cargo:rustc-link-lib=toxcore");
        return Ok(());
    }

    let output = std::process::Command::new("pkg-config")
        .args(["--libs", "--cflags", "toxcore"])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "pkg-config toxcore failed (needed for feature=tox): {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let stdout = String::from_utf8(output.stdout)?;
    for token in stdout.split_whitespace() {
        if let Some(path) = token.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        } else if let Some(lib) = token.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
    Ok(())
}
