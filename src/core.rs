use std::{error::Error, fs, io::Read, path::{Path, PathBuf}, process::Command};

pub type Res<T> = Result<T, Box<dyn Error>>;
const API: &str = "https://www.steamgriddb.com/api/v2";

pub struct Icon { pub bytes: Vec<u8> }

/// "Elden.Ring_[Repack] v1.02" -> "Elden Ring"
pub fn clean(name: &str) -> String {
    let mut depth = 0;
    let plain: String = name.chars().filter_map(|c| match c {
        '[' | '(' => { depth += 1; None }
        ']' | ')' => { depth -= 1; None }
        _ if depth > 0 => None,
        '.' | '_' => Some(' '),
        c => Some(c),
    }).collect();
    let is_version = |w: &str| w.len() > 1 && w.starts_with(['v', 'V']) && w[1..].starts_with(|c: char| c.is_ascii_digit());
    plain.split_whitespace().take_while(|w| !is_version(w)).collect::<Vec<_>>().join(" ")
}

fn get(key: &str, url: &str) -> Res<Vec<serde_json::Value>> {
    let json: serde_json::Value = ureq::get(url).set("Authorization", &format!("Bearer {key}")).call()?.into_json()?;
    Ok(json["data"].as_array().cloned().unwrap_or_default())
}

pub fn games(key: &str, query: &str) -> Res<Vec<(u64, String)>> {
    let mut url = ureq::get(API).request_url()?.as_url().clone();
    url.path_segments_mut().map_err(|_| "bad URL")?.extend(["search", "autocomplete", query]);
    Ok(get(key, url.as_str())?.iter()
        .filter_map(|g| Some((g["id"].as_u64()?, g["name"].as_str()?.to_owned())))
        .collect())
}

pub fn icon_urls(key: &str, id: u64) -> Res<Vec<String>> {
    let url = format!("{API}/icons/game/{id}?mimes=image/vnd.microsoft.icon&types=static");
    Ok(get(key, &url)?.iter().filter_map(|i| i["url"].as_str().map(str::to_owned)).collect())
}

/// Downloads an .ico and keeps it only if it has transparent pixels.
pub fn fetch(url: &str) -> Res<Option<(Icon, image::RgbaImage)>> {
    let mut bytes = Vec::new();
    ureq::get(url).call()?.into_reader().take(5_000_000).read_to_end(&mut bytes)?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Ico)?.to_rgba8();
    let transparent = img.pixels().any(|p| p[3] < 250);
    Ok(transparent.then(|| (Icon { bytes }, img)))
}

fn attrib(flags: &[&str], path: &Path) -> Res<()> {
    let mut cmd = Command::new("attrib");
    cmd.args(flags).arg(path);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x08000000); // no console window
    if !cmd.status()?.success() { return Err("attrib failed".into()); }
    Ok(())
}

pub fn apply(folder: &Path, icon: &Icon) -> Res<()> {
    // A new file name each time stops Explorer from showing a cached icon.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let name = format!("folder-{stamp}.ico");
    let ico = folder.join(&name);
    fs::write(&ico, &icon.bytes)?;
    attrib(&["+h"], &ico)?;

    let ini = folder.join("desktop.ini");
    if ini.exists() {
        attrib(&["-h", "-s", "-r"], &ini)?;
        let backup = folder.join("desktop.ini.bak");
        if !backup.exists() { fs::copy(&ini, backup)?; }
    }
    fs::write(&ini, format!("[.ShellClassInfo]\r\nIconResource={name},0\r\n"))?;
    attrib(&["+h", "+s"], &ini)?;
    attrib(&["+r"], folder)?; // tells Explorer to read desktop.ini
    let _ = Command::new("ie4uinit.exe").arg("-show").status();
    Ok(())
}

fn key_file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into())).join("icon-key.txt")
}
pub fn load_key() -> String { fs::read_to_string(key_file()).unwrap_or_default() }
pub fn save_key(key: &str) { let _ = fs::write(key_file(), key.trim()); }

#[cfg(test)]
mod tests {
    #[test]
    fn cleans_folder_names() {
        assert_eq!(super::clean("Elden.Ring_[Repack] v1.02"), "Elden Ring");
    }
}
