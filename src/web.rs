//! Web search through DuckDuckGo images (unofficial endpoint, no key needed).
use crate::core::{Icon, Res};
use std::io::{Cursor, Read};

const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";

fn get(url: &str) -> ureq::Request {
    ureq::get(url).set("User-Agent", AGENT).set("Referer", "https://duckduckgo.com/")
        .timeout(std::time::Duration::from_secs(10))
}

pub fn search(query: &str) -> Res<Vec<String>> {
    let q = format!("{query} game icon png");
    let page = get("https://duckduckgo.com/").query("q", &q).call()?.into_string()?;
    let token: String = page.split("vqd=").nth(1).ok_or("Web search is unavailable right now.")?
        .trim_start_matches(['"', '\'']).chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    let json: serde_json::Value = get("https://duckduckgo.com/i.js")
        .query("q", &q).query("vqd", &token).query("o", "json").query("l", "us-en")
        .query("f", ",,,type:transparent,,")
        .call()?.into_json()?;
    let results = json["results"].as_array().ok_or("Web search returned no results.")?;
    Ok(results.iter().filter_map(|r| r["image"].as_str().map(str::to_owned)).collect())
}

/// Keeps transparent PNG or ICO images and turns them into an .ico.
pub fn fetch(url: &str) -> Res<Option<(Icon, image::RgbaImage)>> {
    let mut data = Vec::new();
    get(url).call()?.into_reader().take(5_000_000).read_to_end(&mut data)?;
    let mut img = image::load_from_memory(&data)?;
    if !img.to_rgba8().pixels().any(|p| p[3] < 250) { return Ok(None); }
    if img.width() > 256 || img.height() > 256 {
        img = img.resize(256, 256, image::imageops::FilterType::Lanczos3);
    }
    // Centre on a transparent square so the icon is not stretched.
    let side = img.width().max(img.height());
    let mut square = image::RgbaImage::new(side, side);
    image::imageops::overlay(&mut square, &img.to_rgba8(), ((side - img.width()) / 2).into(), ((side - img.height()) / 2).into());
    let mut bytes = Cursor::new(Vec::new());
    square.write_to(&mut bytes, image::ImageFormat::Ico)?;
    Ok(Some((Icon { bytes: bytes.into_inner() }, square)))
}
