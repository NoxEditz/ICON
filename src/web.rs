//! Web search through Bing image results (no key needed).
use crate::core::{Icon, Res};
use std::io::{Cursor, Read};

const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";

fn get(url: &str) -> ureq::Request {
    ureq::get(url).set("User-Agent", AGENT).set("Referer", "https://www.bing.com/")
        .timeout(std::time::Duration::from_secs(10))
}

pub fn search(query: &str) -> Res<Vec<String>> {
    let name = query.split_whitespace().filter(|w| !w.eq_ignore_ascii_case("icon")).collect::<Vec<_>>().join(" ");
    let page = get("https://www.bing.com/images/search")
        .query("q", &format!("{name} game icon png"))
        .query("qft", "+filterui:photo-transparent")
        .call()?.into_string()?;
    let links = links(&page);
    if links.is_empty() { return Err("Web search found nothing. Try another name, or use your own image.".into()); }
    Ok(links)
}

/// Bing keeps each full-size image address in an escaped "murl" field.
fn links(page: &str) -> Vec<String> {
    page.split("murl&quot;:&quot;").skip(1)
        .filter_map(|part| part.split("&quot;").next())
        .map(|url| url.replace("&amp;", "&"))
        .collect()
}

/// Keeps transparent PNG or ICO images and turns them into an .ico.
pub fn fetch(url: &str) -> Res<Option<(Icon, image::RgbaImage)>> {
    let mut data = Vec::new();
    get(url).call()?.into_reader().take(5_000_000).read_to_end(&mut data)?;
    convert(&data)
}

/// Turns PNG or ICO bytes into a square .ico, if the image has transparency.
pub fn convert(data: &[u8]) -> Res<Option<(Icon, image::RgbaImage)>> {
    let mut img = image::load_from_memory(data)?;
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

#[cfg(test)]
mod tests {
    #[test]
    fn reads_bing_links() {
        let page = "m=\"{&quot;murl&quot;:&quot;https://a.test/i.png?x=1&amp;y=2&quot;}\"";
        assert_eq!(super::links(page), ["https://a.test/i.png?x=1&y=2"]);
    }
}
