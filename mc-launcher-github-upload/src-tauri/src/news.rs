use reqwest::Client;
use serde::Deserialize;

use crate::models::{OfficialNewsItem, PatchNoteDetail};

const USER_AGENT: &str = "VoidCraftLauncher/1.0.0";
const MOJANG_CONTENT_BASE: &str = "https://launchercontent.mojang.com";

#[derive(Debug, Deserialize)]
struct JavaPatchNotesApi {
    entries: Vec<JavaPatchEntryRaw>,
}

#[derive(Debug, Deserialize)]
struct JavaPatchEntryRaw {
    id: String,
    title: String,
    #[serde(default)]
    version: String,
    #[serde(rename = "type", default)]
    entry_type: String,
    #[serde(default)]
    date: String,
    #[serde(rename = "shortText", default)]
    short_text: String,
    image: Option<PatchImageRaw>,
    #[serde(rename = "contentPath", default)]
    content_path: String,
}

#[derive(Debug, Deserialize)]
struct PatchImageRaw {
    url: String,
}

#[derive(Debug, Deserialize)]
struct PatchDetailApi {
    #[serde(default)]
    title: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    body: String,
    image: Option<PatchImageRaw>,
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {e}"))
}

fn resolve_mojang_image(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with('/') {
        format!("{MOJANG_CONTENT_BASE}{trimmed}")
    } else if trimmed.is_empty() {
        String::new()
    } else {
        format!("{MOJANG_CONTENT_BASE}/{trimmed}")
    }
}

pub async fn fetch_official_mc_news(limit: usize) -> Result<Vec<OfficialNewsItem>, String> {
    let http = client()?;
    let resp = http
        .get(format!("{MOJANG_CONTENT_BASE}/v2/javaPatchNotes.json"))
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar notícias oficiais da Mojang: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Mojang Patch Notes retornou status {}", resp.status()));
    }

    let parsed: JavaPatchNotesApi = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de Patch Notes da Mojang: {e}"))?;

    let mut releases: Vec<JavaPatchEntryRaw> = parsed
        .entries
        .iter()
        .filter(|e| e.entry_type == "release")
        .take(limit)
        .map(|e| JavaPatchEntryRaw {
            id: e.id.clone(),
            title: e.title.clone(),
            version: e.version.clone(),
            entry_type: e.entry_type.clone(),
            date: e.date.clone(),
            short_text: e.short_text.clone(),
            image: e.image.as_ref().map(|i| PatchImageRaw { url: i.url.clone() }),
            content_path: e.content_path.clone(),
        })
        .collect();

    if releases.len() < limit {
        for e in parsed.entries {
            if releases.len() >= limit {
                break;
            }
            if !releases.iter().any(|r| r.id == e.id) {
                releases.push(e);
            }
        }
    }

    Ok(releases
        .into_iter()
        .map(|e| {
            let img_url = e
                .image
                .as_ref()
                .map(|i| resolve_mojang_image(&i.url))
                .unwrap_or_default();
            OfficialNewsItem {
                id: e.id,
                title: e.title,
                version: e.version,
                release_type: e.entry_type,
                date: e.date,
                short_text: e.short_text.trim().to_string(),
                image_url: img_url,
                content_path: e.content_path,
                read_more_url: "https://www.minecraft.net/en-us/article".to_string(),
            }
        })
        .collect())
}

pub async fn fetch_patch_note_detail(content_path: &str) -> Result<PatchNoteDetail, String> {
    let trimmed = content_path.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return Err("Caminho do patch note vazio.".to_string());
    }

    let url = if trimmed.starts_with("v2/") {
        format!("{MOJANG_CONTENT_BASE}/{trimmed}")
    } else {
        format!("{MOJANG_CONTENT_BASE}/v2/{trimmed}")
    };

    let http = client()?;
    let resp = http
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao carregar detalhes do patch note: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Mojang retornou {} ao ler patch note.", resp.status()));
    }

    let detail: PatchDetailApi = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de patch note: {e}"))?;

    Ok(PatchNoteDetail {
        title: detail.title,
        version: detail.version,
        body_html: detail.body,
        image_url: detail.image.map(|i| resolve_mojang_image(&i.url)),
    })
}
