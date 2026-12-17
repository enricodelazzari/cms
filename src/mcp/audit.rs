//! Records what Claude changes through MCP in the spatie activity log, caused by the token's user.

use serde::Serialize;
use serde_json::{Map, Value, json};
use spatie_activitylog::{ActivityLog, Attributes, ModelRef};

use crate::models::User;

pub const LOG_NAME: &str = "mcp";

/// One activity entry: `event` is `created`, `updated`, `deleted`, `published`, ...
pub struct Entry {
    pub event: &'static str,
    pub subject: Option<ModelRef>,
    pub description: String,
    pub changes: Option<Attributes>,
    pub properties: Attributes,
}

impl Entry {
    pub fn new(event: &'static str, subject: Option<ModelRef>, description: impl Into<String>) -> Self {
        Self {
            event,
            subject,
            description: description.into(),
            changes: None,
            properties: Attributes::new(),
        }
    }

    pub fn changes(mut self, changes: Option<Attributes>) -> Self {
        self.changes = changes;
        self
    }

    pub fn property(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.properties.insert(key.into(), value.into());
        self
    }

    pub async fn log(self, user: &User) -> Result<(), spatie_activitylog::Error> {
        let logger = laravel::resolve::<ActivityLog>().await?;
        let mut pending = logger
            .activity()
            .in_log(LOG_NAME)
            .event(self.event)
            .caused_by_model(user)?
            .with_properties(self.properties);
        if let Some(subject) = self.subject {
            pending = pending.performed_on(subject);
        }
        if let Some(changes) = self.changes {
            pending = pending.with_changes(changes);
        }
        pending.log(self.description).await?;
        Ok(())
    }
}

/// The fields that differ between two serializations, in the activity log's
/// `{"attributes": new, "old": old}` shape. `None` when nothing but timestamps changed.
pub fn diff(before: &impl Serialize, after: &impl Serialize) -> Option<Attributes> {
    let (Ok(Value::Object(before)), Ok(Value::Object(after))) =
        (serde_json::to_value(before), serde_json::to_value(after))
    else {
        return None;
    };
    let mut new = Map::new();
    let mut old = Map::new();
    for (key, value) in &after {
        if key == "updated_at" || before.get(key) == Some(value) {
            continue;
        }
        new.insert(key.clone(), value.clone());
        old.insert(key.clone(), before.get(key).cloned().unwrap_or(Value::Null));
    }
    if new.is_empty() {
        return None;
    }
    let Value::Object(changes) = json!({ "attributes": new, "old": old }) else {
        unreachable!()
    };
    Some(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_lists_changed_fields_only() {
        let changes = diff(
            &json!({ "title": "A", "content": "x", "updated_at": 1 }),
            &json!({ "title": "B", "content": "x", "updated_at": 2 }),
        )
        .unwrap();
        assert_eq!(
            Value::Object(changes),
            json!({ "attributes": { "title": "B" }, "old": { "title": "A" } })
        );
        assert!(diff(&json!({ "a": 1 }), &json!({ "a": 1 })).is_none());
    }
}
