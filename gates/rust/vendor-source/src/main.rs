//! Copy pinned Rust source with the repository's per-file attribution header.

use std::error::Error;
use std::fs;
use std::path::Path;

fn copy(source: &Path, destination: &Path, header: &str) -> Result<(), Box<dyn Error>> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return Err(format!("refusing source symlink: {}", source.display()).into());
    }
    if metadata.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy(&entry.path(), &destination.join(entry.file_name()), header)?;
        }
    } else if source
        .extension()
        .is_some_and(|extension| extension == "rs")
    {
        fs::write(
            destination,
            format!("{header}{}", fs::read_to_string(source)?),
        )?;
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        return Err("usage: vendor-source SOURCE DESTINATION CRATE@REV UPSTREAM SPDX".into());
    }
    let source = Path::new(&args[0]);
    let destination = Path::new(&args[1]);
    let (_, revision) = args[2].split_once('@').ok_or("expected CRATE@REV")?;
    let mut head = fs::read_to_string(source.join(".git/HEAD"))?;
    if let Some(reference) = head.trim().strip_prefix("ref: ") {
        head = fs::read_to_string(source.join(".git").join(reference))?;
    }
    if head.trim() != revision {
        return Err("source must be checked out at the exact revision".into());
    }
    if destination.exists() {
        return Err("destination already exists; use a new destination".into());
    }
    let header = format!(
        "// vendored from {} ({}), SPDX: {}\n",
        args[2], args[3], args[4]
    );
    fs::create_dir(destination)?;
    for name in [
        "Cargo.toml",
        "LICENSE",
        "README.md",
        "CHANGELOG.md",
        "src",
        "tests",
        "examples",
        "images",
    ] {
        let path = source.join(name);
        if path.exists() {
            copy(&path, &destination.join(name), &header)?;
        }
    }
    for required in ["Cargo.toml", "LICENSE", "src/lib.rs"] {
        if !destination.join(required).is_file() {
            return Err(format!("vendored source missing {required}").into());
        }
    }
    println!("Vendored {} with license and Rust attribution", args[2]);
    Ok(())
}
