# Rust CMS

Un CMS in stile WordPress che genera **siti statici** da pubblicare su **S3** (o qualunque storage S3-compatibile: R2, Spaces, MinIO), costruito su [Laravel for Rust](https://laravel.com/rust).

L'interfaccia principale è un **server MCP**: colleghi Claude e gli chiedi di scrivere articoli, creare pagine e menu, caricare immagini e pubblicare il sito. Un'admin Inertia/React serve per rivedere e ritoccare quello che Claude ha scritto.

```
Claude ──MCP──▶ Laravel for Rust (contenuti in DB) ──site:build──▶ HTML statico ──deploy incrementale──▶ S3
                       ▲
                Admin Inertia (/admin)
```

## Stack

| Parte | Tecnologia |
| --- | --- |
| Framework | `laravel-rust` 0.4 (Axum + Tokio), SQLite in sviluppo, PostgreSQL in produzione/CI |
| Slug | `spatie-laravel-sluggable` |
| Media e conversioni immagini | `spatie-laravel-medialibrary` |
| Registro attività | `spatie-laravel-activitylog` |
| Temi | `minijinja` (template sul disco in `themes/<nome>/`) |
| Markdown | `pulldown-cmark` (tabelle, note, task list, ancore) |
| Admin | Inertia v3 + React + TypeScript + Tailwind |
| MCP | server JSON-RPC proprio (`src/mcp`), HTTP streamable + stdio, revisione `2025-06-18` |

Filament per Rust (`filament-rust`) è ancora dichiarato "not ready for use", quindi l'admin è scritta con Inertia.

## Avvio rapido

```shell
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate --seed          # admin@example.com / password
npm ci && npm run build              # asset dell'admin
cargo run -- serve                   # http://localhost:8000/admin
cargo run -- queue:work              # in un altro terminale: esegue build e job dei media
```

### Collegare Claude

```shell
cargo run -- mcp:token --email=admin@example.com --name="Claude"
```

Il comando stampa il token (mostrato una sola volta) e la configurazione pronta da incollare:

```shell
claude mcp add --transport http cms http://localhost:8000/api/mcp \
  --header "Authorization: Bearer cms_…"
```

Per Claude Desktop usa il trasporto stdio (`cms mcp:serve --token=…`), con lo snippet JSON stampato dal comando. Puoi creare e revocare i token anche da **Admin → API tokens**.

Poi chiedi a Claude, per esempio: *"Crea il sito di una pasticceria: home, chi siamo, contatti, un menu e tre articoli con immagini, poi pubblica e fai il deploy."*

Strumenti, risorse e prompt sono documentati in [`docs/mcp.md`](docs/mcp.md).

## Pubblicazione

```shell
cargo run -- site:build            # genera in storage/app/site (disco `site-build`)
cargo run -- site:build --deploy   # e sincronizza sul disco `site`
```

Le stesse build si lanciano dall'MCP (`build_site`) o dall'admin, e vengono messe in coda: serve un `queue:work` attivo. L'ultima build si può sfogliare su `http://localhost:8000/_site/`.

Cosa viene generato:
- la home, paginata;
- gli articoli secondo `post_permalink` (default `/{year}/{month}/{slug}/`);
- le pagine annidate (`/genitore/figlia/`);
- gli archivi `/category/…/` e `/tag/…/`;
- `feed.xml`, `sitemap.xml`, `robots.txt` e `404.html`;
- gli asset del tema e i media con le loro conversioni.

Escono solo i contenuti `published` con `published_at` già passato.

Il deploy è **incrementale**: sul bucket c'è un manifest (`.cms-manifest.json`) con lo SHA-256 di ogni file. Vengono caricati solo i file cambiati e cancellati quelli spariti.

### Deploy su S3

```ini
SITE_DISK_DRIVER=s3
SITE_AWS_BUCKET=www.example.com
SITE_AWS_DEFAULT_REGION=eu-south-1
SITE_AWS_ACCESS_KEY_ID=...
SITE_AWS_SECRET_ACCESS_KEY=...
# opzionali: SITE_AWS_PREFIX, SITE_AWS_ENDPOINT (R2/MinIO), SITE_AWS_URL, SITE_AWS_USE_PATH_STYLE_ENDPOINT
```

I `SITE_AWS_*` vuoti ripiegano sui corrispondenti `AWS_*`. Imposta anche `base_url` nelle impostazioni del sito: deve essere l'URL pubblico, per esempio il dominio CloudFront o il bucket website.

## Temi

Un tema è una cartella `themes/<nome>/` con:
- i template `layout.html`, `index.html`, `single.html`, `page.html`, `archive.html` e `404.html`;
- i template opzionali `page-<template>.html`;
- la cartella `assets/`.

I template che mancano ripiegano su `themes/default`. Le variabili di contesto (`site`, `menus`, `post`, `posts`, `pagination`, `seo`, …) e gli helper (`url()`, `asset()`, `date()`) sono descritti nella risorsa MCP `cms://theme/guide`, che trovi in `src/mcp/guide.md`.

## Struttura

```
src/models/        Post (articoli e pagine), Term, Menu, Setting/SiteSettings, ApiToken, Build
src/publishing/    temi, rendering, permalink, deploy incrementale
src/jobs/          BuildSite (build in coda, con lock per evitarne due insieme)
src/media/         libreria media (Spatie), import da URL limitato agli host pubblici
src/mcp/           protocollo, trasporti HTTP/stdio, tool, risorse, prompt, audit
src/http/handlers/admin/  admin Inertia
themes/default/    tema predefinito (responsive, dark mode, senza JS né CDN)
```

## Sviluppo

```shell
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
npm run types:check && npm run check
```

## Limiti noti

- La libreria media genera le conversioni di GIF, WebP e AVIF solo se è installato ImageMagick 7 (`magick`). JPEG e PNG funzionano sempre.
- Il lock che impedisce due build insieme vale tra processi diversi solo con `CACHE_STORE` impostato su `database` o `redis`.
- Se svuoti il bucket a mano lasciando il manifest, il deploy successivo non carica nulla. Per forzare un caricamento completo cancella `.cms-manifest.json`.
- Il sistema è pensato per un solo sito per installazione; il multi-sito non è supportato.
