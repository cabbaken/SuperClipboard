use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    pub path: String,
    pub name: String,
    pub directory: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub text: Option<String>,
    pub html: Option<String>,
    pub rtf: Option<String>,
    pub image: Option<Vec<u8>>,
    pub files: Option<Vec<FileRef>>,
    pub source_id: String,
    pub source_name: String,
    pub attribution: String,
    pub provenance: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub id: String,
    pub origin_device: String,
    pub captured_at: Option<i64>,
    pub observed_at: i64,
    pub provenance: String,
    pub source_id: String,
    pub source_name: String,
    pub attribution: String,
    pub kind: String,
    pub preview: String,
    pub text_hash: Option<String>,
    pub image_hash: Option<String>,
    pub image_size: Option<u64>,
    pub html_hash: Option<String>,
    pub rtf_hash: Option<String>,
    pub files: Vec<FileRef>,
    pub pinned: bool,
    pub local_only: bool,
    pub updated_at: i64,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub text: String,
    pub source: String,
    pub kind: String,
    pub pinned: bool,
    pub offset: u32,
    pub limit: u32,
}
#[derive(Serialize)]
pub struct Page {
    pub blocks: Vec<Block>,
    pub total: i64,
}
#[derive(Serialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub count: i64,
}
#[derive(Serialize, Default)]
pub struct Stats {
    pub total: i64,
    pub pinned: i64,
    pub text: i64,
    pub image: i64,
    pub files: i64,
    pub bytes: i64,
    pub sources: Vec<Source>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub background: String,
    pub paused: bool,
    pub retention: u32,
    pub excluded_apps: Vec<String>,
    pub shortcut: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            background: String::new(),
            paused: false,
            retention: 1000,
            excluded_apps: vec![],
            shortcut: "CommandOrControl+Shift+Space".into(),
        }
    }
}
#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub added: usize,
    pub existing: usize,
}
