use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Key/value site options, like WordPress' `wp_options`.
#[model]
pub struct Setting {
    pub id: i64,
    pub key: String,
    pub value: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The typed view of every setting the CMS understands. Missing keys fall back to defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteSettings {
    pub title: String,
    pub tagline: String,
    /// Public URL the static site is served from, e.g. https://www.example.com
    pub base_url: String,
    pub language: String,
    pub theme: String,
    pub posts_per_page: u32,
    /// When set, this page is rendered at "/" instead of the post index.
    pub front_page_id: Option<i64>,
    /// URL pattern for posts; supports {slug}, {year}, {month}, {day}.
    pub post_permalink: String,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            title: "My Site".into(),
            tagline: "Just another static site".into(),
            base_url: "http://localhost:8000".into(),
            language: "en".into(),
            theme: "default".into(),
            posts_per_page: 10,
            front_page_id: None,
            post_permalink: "/{year}/{month}/{slug}/".into(),
        }
    }
}

impl SiteSettings {
    pub async fn load() -> laravel::Result<Self> {
        let mut object = serde_json::Map::new();
        for setting in Setting::all().await? {
            object.insert(setting.key, setting.value);
        }
        Ok(serde_json::from_value(serde_json::Value::Object(object)).unwrap_or_default())
    }

    /// Persists one key. Unknown keys are kept, so themes may define their own options.
    pub async fn put(key: &str, value: serde_json::Value) -> laravel::Result<()> {
        match Setting::query().filter(Setting::key.eq(key)).first().await? {
            Some(mut setting) => {
                laravel::model::update!(setting { value }).await?;
            }
            None => {
                laravel::model::create!(Setting { key, value }).await?;
            }
        }
        Ok(())
    }
}
