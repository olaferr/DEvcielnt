//! Najnowsze filmy kanału @szefdevv z publicznego kanału RSS (bez klucza API).
use crate::{Error, Result};
use serde::Serialize;

const FEED: &str = "https://www.youtube.com/feeds/videos.xml?channel_id=UCWRT_v2v0eJXMJlLySpyrHw";

#[derive(Serialize)]
pub struct Video { pub id: String, pub title: String, pub published: String }

pub async fn latest(http: &reqwest::Client) -> Result<Vec<Video>> {
    let xml = http.get(FEED).send().await?.error_for_status()?.text().await?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| Error::Unsupported(e.to_string()))?;
    Ok(doc.descendants().filter(|n| n.has_tag_name("entry")).filter_map(|entry| {
        let field = |name: &str| entry.children().find(|c| c.has_tag_name(name))?.text().map(String::from);
        Some(Video { id: field("videoId")?, title: field("title")?, published: field("published")? })
    }).collect())
}
