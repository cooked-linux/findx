use std::{env, fs, path::PathBuf, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is missing")?);
    let mut icons = fs::read_dir("icons")?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    icons.retain(|path| path.extension().is_some_and(|ext| ext == "svg"));
    icons.sort();
    let mut xml = String::from("<gresources><gresource prefix=\"/org/findx/ui/icons\">\n");
    for icon in icons {
        let name = icon
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Invalid icon name")?;
        xml.push_str(&format!(
            "<file alias=\"scalable/actions/findx-{name}\">icons/{name}</file>\n"
        ));
    }
    xml.push_str("</gresource></gresources>\n");
    let manifest = PathBuf::from("icons.gresource.xml");
    fs::write(out.join(&manifest), xml)?;
    let status = Command::new("glib-compile-resources")
        .arg(out.join(manifest))
        .arg("--sourcedir=.")
        .arg(format!(
            "--target={}",
            out.join("icons.gresource").display()
        ))
        .status()?;
    if !status.success() {
        return Err("glib-compile-resources failed".into());
    }
    println!("cargo:rerun-if-changed=icons");
    Ok(())
}
