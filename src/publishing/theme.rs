use std::path::{Path, PathBuf};

use laravel::time::Timestamp;
use laravel::time::fmt::strtime;
use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, ErrorKind, Output, State, Value, escape_formatter, path_loader};

pub const DEFAULT_THEME: &str = "default";
const DEFAULT_DATE_FORMAT: &str = "%B %-d, %Y";

/// A minijinja environment over `themes/<name>/`, falling back to the default theme per template.
pub struct Theme {
    pub name: String,
    dir: PathBuf,
    env: Environment<'static>,
}

impl Theme {
    pub fn load(name: &str, base_url: &str) -> Self {
        let themes = laravel::config().app.base_path.join("themes");
        let name = match !name.contains(['/', '\\', '.']) && themes.join(name).is_dir() {
            true => name.to_owned(),
            false => DEFAULT_THEME.to_owned(),
        };
        let dir = themes.join(&name);

        let mut env = Environment::new();
        let primary = path_loader(&dir);
        let fallback = path_loader(themes.join(DEFAULT_THEME));
        env.set_loader(move |template| match primary(template)? {
            Some(source) => Ok(Some(source)),
            None => fallback(template),
        });
        env.set_formatter(format_value);
        if let Ok(syntax) = SyntaxConfig::builder().trim_blocks(true).lstrip_blocks(true).build() {
            env.set_syntax(syntax);
        }
        register_helpers(&mut env, base_url);

        Self { name, dir, env }
    }

    pub fn has_template(&self, template: &str) -> bool {
        self.env.get_template(template).is_ok()
    }

    pub fn render(&self, template: &str, context: Value) -> laravel::Result<String> {
        let rendered = self
            .env
            .get_template(template)
            .and_then(|template| template.render(context));
        rendered.map_err(|error| laravel::Error::msg(format!("theme `{}`: {}", self.name, describe(&error))))
    }

    /// Every file under the theme's `assets/` directory, keyed by its path relative to it.
    pub async fn assets(&self) -> laravel::Result<Vec<(String, Vec<u8>)>> {
        let root = self.dir.join("assets");
        let mut files = Vec::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
                continue;
            };
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                if entry.file_type().await?.is_dir() {
                    pending.push(path);
                } else {
                    files.push((relative(&root, &path), tokio::fs::read(&path).await?));
                }
            }
        }
        files.sort();
        Ok(files)
    }
}

fn register_helpers(env: &mut Environment<'static>, base_url: &str) {
    let base = base_url.trim_end_matches('/').to_owned();
    let url = move |path: &str| absolute_url(&base, path);
    let asset_url = url.clone();

    env.add_function("url", url.clone());
    env.add_filter("url", url);
    env.add_function("asset", move |path: &str| {
        asset_url(&format!("/assets/{}", path.trim_start_matches('/')))
    });
    env.add_function("date", format_date);
    env.add_filter("date", format_date);
}

/// Like the default formatter, but renders `none` as empty and leaves `/` unescaped in URLs...
fn format_value(out: &mut Output, state: &mut State, value: &Value) -> Result<(), minijinja::Error> {
    match value.as_str() {
        Some(text) if matches!(state.auto_escape(), AutoEscape::Html) && !value.is_safe() => {
            let escaped = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&#x27;");
            out.write_str(&escaped).map_err(minijinja::Error::from)
        }
        _ if value.is_none() => Ok(()),
        _ => escape_formatter(out, state, value),
    }
}

pub fn absolute_url(base: &str, path: &str) -> String {
    if path.contains("://") || path.starts_with("mailto:") || path.starts_with('#') {
        return path.to_owned();
    }
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn format_date(value: &str, format: Option<&str>) -> Result<String, minijinja::Error> {
    let timestamp: Timestamp = value
        .parse()
        .map_err(|_| minijinja::Error::new(ErrorKind::InvalidOperation, format!("`{value}` is not a timestamp")))?;
    strtime::format(format.unwrap_or(DEFAULT_DATE_FORMAT), timestamp)
        .map_err(|error| minijinja::Error::new(ErrorKind::InvalidOperation, error.to_string()))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn describe(error: &minijinja::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        message.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    message
}
