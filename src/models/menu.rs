use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    pub label: String,
    /// Site-relative ("/about/") or absolute URL.
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<MenuItem>,
}

/// A navigation menu bound to a theme location such as "primary" or "footer".
#[model]
pub struct Menu {
    pub id: i64,
    pub location: String,
    pub name: String,
    pub items: Json<Vec<MenuItem>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
