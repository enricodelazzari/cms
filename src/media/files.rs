use std::sync::OnceLock;

/// What the `library` collection accepts, detected from the file's bytes.
pub const ACCEPTED_MIME_TYPES: [&str; 7] = [
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/svg+xml",
    "image/avif",
    "application/pdf",
];

/// Sniff the MIME type from the content, rejecting anything the library doesn't accept.
pub fn accepted_mime(bytes: &[u8]) -> laravel::Result<&'static str> {
    let format = file_format::FileFormat::from_bytes(bytes);
    let detected = format.media_type();
    ACCEPTED_MIME_TYPES
        .into_iter()
        .find(|mime| *mime == detected)
        .ok_or_else(|| {
            laravel::Error::msg(format!(
                "unsupported file type {detected}; accepted: {}",
                ACCEPTED_MIME_TYPES.join(", ")
            ))
        })
}

/// A lowercase, URL-safe file name whose extension matches its content.
pub fn safe_file_name(name: &str, mime: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let extension = extension.to_ascii_lowercase();
    let extension = match (mime, extension.as_str()) {
        ("image/jpeg", "jpg" | "jpeg") => extension.as_str(),
        ("image/jpeg", _) => "jpg",
        ("image/png", _) => "png",
        ("image/webp", _) => "webp",
        ("image/gif", _) => "gif",
        ("image/svg+xml", _) => "svg",
        ("image/avif", _) => "avif",
        _ => "pdf",
    };
    let stem = slug(stem);
    let stem = if stem.is_empty() { "file" } else { &stem };
    format!("{stem}.{extension}")
}

fn slug(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for character in text.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(100);
    slug.trim_end_matches('-').to_owned()
}

/// The last path segment of a URL, used as the uploaded file's name.
pub fn name_from_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    match path.split_once('/') {
        Some((_, path)) => path.rsplit('/').next().unwrap_or_default().to_owned(),
        None => String::new(),
    }
}

pub fn has_imagemagick() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        std::process::Command::new("magick")
            .arg("-version")
            .output()
            .is_ok_and(|output| output.status.success())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_url_safe_and_match_their_content() {
        assert_eq!(
            safe_file_name("../My Holiday Photo (1).JPEG", "image/jpeg"),
            "my-holiday-photo-1.jpeg"
        );
        assert_eq!(safe_file_name("Café.txt", "image/png"), "caf.png");
        assert_eq!(safe_file_name("", "application/pdf"), "file.pdf");
    }

    #[test]
    fn names_come_from_the_url_path() {
        assert_eq!(name_from_url("https://x.test/a/b/cat.png?s=1"), "cat.png");
        assert_eq!(name_from_url("https://x.test"), "");
    }
}
