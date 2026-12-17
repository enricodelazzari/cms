use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BuildStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
}

/// One run of the static site generator, optionally followed by a deploy to the `site` disk.
#[model]
pub struct Build {
    pub id: i64,
    #[default]
    pub status: BuildStatus,
    #[default]
    pub deploy: bool,
    #[default]
    pub pages_rendered: i32,
    #[default]
    pub files_uploaded: i32,
    pub log: Option<String>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
