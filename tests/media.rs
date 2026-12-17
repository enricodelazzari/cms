use std::io::Cursor;

use app::media;
use base64::Engine;
use image::{ImageFormat, Rgb, RgbImage};
use laravel::http::client;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| Rgb([x as u8, y as u8, 128]));
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

async fn files(disk: &storage::Disk) -> laravel::Result<Vec<String>> {
    disk.all_files("").try_collect().await
}

#[laravel::test]
async fn storing_an_image_generates_webp_conversions(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let item = media::store(png(800, 600), "My Photo!.PNG", Some("A sunset".into())).await?;

    assert_eq!(item.file_name, "my-photo.png");
    assert_eq!(item.mime_type, "image/png");
    assert_eq!(item.alt.as_deref(), Some("A sunset"));
    assert_eq!(item.url, format!("/media/{}/my-photo.png", item.id));
    for name in ["thumb", "medium", "large"] {
        assert_eq!(
            item.conversions[name],
            format!("/media/{}/conversions/my-photo-{name}.webp", item.id)
        );
    }

    let exports = media::export_files().await?;
    let paths: Vec<_> = exports.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths.len(), 4);
    assert!(paths.contains(&item.url.as_str()));
    let thumb = exports
        .iter()
        .find(|file| file.path == item.conversions["thumb"])
        .unwrap();
    let thumb = image::load_from_memory_with_format(&thumb.bytes, ImageFormat::WebP).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (400, 300));

    assert_eq!(media::find(item.id).await?.unwrap().url, item.url);
    assert_eq!(media::list(1, 10).await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn documents_are_stored_without_conversions(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let item = media::store(b"%PDF-1.4\n%%EOF\n".to_vec(), "Brochure 2026", None).await?;

    assert_eq!(item.file_name, "brochure-2026.pdf");
    assert!(item.conversions.is_empty());
    let exports = media::export_files().await?;
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0].bytes, b"%PDF-1.4\n%%EOF\n");

    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;
    let logo = media::store(svg.to_vec(), "logo.svg", None).await?;
    assert_eq!(logo.mime_type, "image/svg+xml");
    assert!(logo.conversions.is_empty());
    Ok(())
}

#[laravel::test]
async fn alt_text_can_be_updated_and_cleared(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let item = media::store(png(20, 20), "dot.png", None).await?;

    let updated = media::update_alt(item.id, Some("A dot".into())).await?.unwrap();
    assert_eq!(updated.alt.as_deref(), Some("A dot"));
    let cleared = media::update_alt(item.id, None).await?.unwrap();
    assert_eq!(cleared.alt, None);
    assert!(media::update_alt(9999, None).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn deleting_removes_the_row_and_files(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let item = media::store(png(40, 30), "gone.png", None).await?;
    assert!(!files(&disk).await?.is_empty());

    assert!(media::delete(item.id).await?);

    assert!(media::find(item.id).await?.is_none());
    assert!(files(&disk).await?.is_empty());
    assert!(media::export_files().await?.is_empty());
    assert!(!media::delete(item.id).await?);
    Ok(())
}

#[laravel::test]
async fn base64_uploads_accept_data_uris_and_reject_other_types(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png(10, 10));

    let item = media::store_base64(&format!("data:image/png;base64,{encoded}"), "x.png", None).await?;
    assert_eq!(item.mime_type, "image/png");

    let text = base64::engine::general_purpose::STANDARD.encode("<?php echo 1;");
    assert!(media::store_base64(&text, "shell.php", None).await.is_err());
    assert!(media::store_base64("not base64!", "x.png", None).await.is_err());
    assert_eq!(media::list(1, 10).await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn remote_files_are_downloaded_and_validated(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = client::fake()
        .with(
            "images.test/cat.png*",
            client::response().header("content-type", "image/png").body(png(30, 30)),
        )
        .with(
            "images.test/page",
            client::response()
                .header("content-type", "text/html")
                .body("<html></html>"),
        );

    let item = media::store_from_url("https://images.test/cat.png?w=1", Some("Cat".into())).await?;
    assert_eq!(item.file_name, "cat.png");
    assert_eq!(item.alt.as_deref(), Some("Cat"));

    assert!(media::store_from_url("https://images.test/page", None).await.is_err());
    assert!(media::store_from_url("file:///etc/passwd", None).await.is_err());
    Ok(())
}
