use std::collections::HashMap;

use laravel::prelude::*;
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};

/// Renders Markdown to HTML with GitHub-flavoured extensions and stable heading anchors.
/// Site-relative links and images (`/media/1/photo.png`) are made absolute against
/// `base_url`, so they work in feeds and in subdirectory deployments alike.
pub fn to_html(markdown: &str, base_url: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_SMART_PUNCTUATION;
    let mut events: Vec<Event> = Parser::new_ext(markdown, options).collect();
    add_heading_ids(&mut events);
    absolutize(&mut events, base_url.trim_end_matches('/'));

    let mut output = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut output, events.into_iter());
    output
}

fn absolutize(events: &mut [Event], base_url: &str) {
    for event in events {
        if let Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) = event
            && dest_url.starts_with('/')
            && !dest_url.starts_with("//")
        {
            *dest_url = CowStr::from(format!("{base_url}{dest_url}"));
        }
    }
}

/// Plain text of a Markdown document, for excerpts and feed descriptions.
pub fn to_text(markdown: &str) -> String {
    let mut text = String::new();
    for event in Parser::new(markdown) {
        match event {
            Event::Text(chunk) | Event::Code(chunk) => text.push_str(&chunk),
            Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::Paragraph | TagEnd::Heading(_)) => text.push(' '),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Shortens text to at most `limit` characters on a word boundary.
pub fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let cut: String = text.chars().take(limit).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{}…", cut.trim_end_matches(|c: char| c.is_ascii_punctuation()))
}

fn add_heading_ids(events: &mut [Event]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for index in 0..events.len() {
        let Event::Start(Tag::Heading { id, .. }) = &events[index] else {
            continue;
        };
        if let Some(id) = id {
            seen.entry(id.to_string()).or_default();
            continue;
        }

        let text: String = events[index + 1..]
            .iter()
            .take_while(|event| !matches!(event, Event::End(TagEnd::Heading(_))))
            .filter_map(|event| match event {
                Event::Text(text) | Event::Code(text) => Some(text.as_ref()),
                _ => None,
            })
            .collect();
        let base = match text.ascii().slug() {
            slug if slug.is_empty() => "section".to_owned(),
            slug => slug,
        };
        let count = seen.entry(base.clone()).or_default();
        let anchor = if *count == 0 { base } else { format!("{base}-{count}") };
        *count += 1;

        if let Event::Start(Tag::Heading { id, .. }) = &mut events[index] {
            *id = Some(CowStr::from(anchor));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_extensions_and_heading_ids() {
        let html = to_html(
            "# Hello World\n\n## Hello World\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n~~old~~\n\n- [x] done\n\nNote[^1]\n\n[^1]: A footnote.\n",
            "https://example.com",
        );

        assert!(html.contains(r#"<h1 id="hello-world">Hello World</h1>"#));
        assert!(html.contains(r#"<h2 id="hello-world-1">Hello World</h2>"#));
        assert!(html.contains("<table>"));
        assert!(html.contains("<del>old</del>"));
        assert!(html.contains(r#"type="checkbox""#));
        assert!(html.contains("footnote-definition"));
    }

    #[test]
    fn site_relative_urls_become_absolute() {
        let html = to_html(
            "![a](/media/1/a.png) [b](/about/) [c](//cdn.example.com/x) [d](#top)",
            "https://example.com/",
        );

        assert!(html.contains(r#"src="https://example.com/media/1/a.png""#));
        assert!(html.contains(r#"href="https://example.com/about/""#));
        assert!(html.contains(r#"href="//cdn.example.com/x""#));
        assert!(html.contains(r##"href="#top""##));
    }

    #[test]
    fn explicit_heading_ids_are_kept() {
        assert!(to_html("## Intro {#start}", "").contains(r#"<h2 id="start">Intro</h2>"#));
    }

    #[test]
    fn extracts_and_truncates_plain_text() {
        let text = to_text("# Title\n\nSome **bold** text with `code`.");

        assert_eq!(text, "Title Some bold text with code.");
        assert_eq!(truncate("one two three four", 9), "one two…");
        assert_eq!(truncate("short", 10), "short");
    }
}
