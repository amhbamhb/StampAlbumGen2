use super::database::run_stampworld_file_import;
use super::{canonical_album_dir_name, resolve_runtime_albums_root};
use crate::progress::ProgressIndicator;

pub async fn run_scraping_mode(
    cli: &crate::cli::Cli,
    show_progress: bool,
    source: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if source == "pdf" {
        return run_stampworld_file_import(cli);
    }
    use crate::commands_file_generator::CommandsFileGenerator;
    use log::{error, info, warn};

    let using_extract_file = !crate::stampworld::state::EXTRACT_FILE_NAME
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
        .is_empty();
    // Disable progress output entirely when using a local extract file so
    // the output remains consistent with database-only runs used in parity
    // testing.
    let progress = ProgressIndicator::new_with_config(show_progress && !using_extract_file);

    // Require site_name for scraping. If the caller explicitly passed
    // --site-name but set it to the literal value 'stampworld' (the
    // default/source name), prefer the provided --album-name when
    // available. This prevents constructing URLs like
    // '/en/stamps/stampworld/...' when the intended album slug is the
    // album name (e.g. 'New-Brunswick'). If neither is provided, exit.
    let site_name = if let Some(s) = cli.site_name.clone() {
        if s.to_lowercase() == "stampworld" {
            if let Some(a) = cli.album_name.clone() {
                a.clone()
            } else {
                s
            }
        } else {
            s
        }
    } else if let Some(a) = cli.album_name.clone() {
        a.clone()
    } else {
        progress.finish_with_error("Missing site name for scraping");
        eprintln!("You started the program in scraping mode but did not provide the site name.");
        eprintln!(
            "Please provide the site using --site-name (for example: --site-name 'Great-Britain') or supply --album-name so the program can infer the site."
        );
        eprintln!("If you're not sure what to put, here's the full help text:\n");
        // This would need to be handled by the caller
        return Err("Missing site name for scraping".into());
    };
    let requested_album_name = cli.album_name.clone().unwrap_or_else(|| site_name.clone());

    let album_name = if source == "us1847" {
        "US-".to_string() + &requested_album_name
    } else {
        requested_album_name
    };

    // Always keep scrape DB/images rooted by country/site so subsequent Colnect
    // enrichment resolves to the same folder.
    let storage_base_name = if source == "us1847" {
        album_name.clone()
    } else {
        site_name.clone()
    };
    let canonical_storage_dir = canonical_album_dir_name(&storage_base_name);

    if source != "us1847"
        && canonical_album_dir_name(&album_name).to_lowercase()
            != canonical_storage_dir.to_lowercase()
    {
        warn!(
            "album-name '{}' differs from site-name '{}'; storage/output will use '{}' so StampWorld and Colnect share one folder",
            album_name, site_name, canonical_storage_dir
        );
        eprintln!(
            "Warning: --album-name '{}' differs from --site-name '{}'. Using '{}' as shared storage base.",
            album_name, site_name, canonical_storage_dir
        );
    }

    if !using_extract_file {
        progress.set_message(&format!(
            "📋 Setting up scrape: {} → {} ({}..{})",
            site_name, album_name, cli.start_year, cli.end_year
        ));
        progress.set_message(
            &format!(
                "Starting StampWorld scrape for site='{}' album='{}' years={}..{} overwrite_images={} overwrite_album={}",
                site_name,
                album_name,
                cli.start_year,
                cli.end_year,
                cli.overwrite_images,
                cli.overwrite_album
            )
        );
    }

    // Build a CommandsFileGenerator and invoke the collector
    if !using_extract_file {
        progress.set_message("⚙️ Configuring data collector...");
    }
    // Keep scrape outputs in a canonical country/site-based folder.
    let albums_root = resolve_runtime_albums_root();

    let mut cfg = CommandsFileGenerator {
        album_name: album_name.clone(),
        country: site_name.clone(),
        album_path: albums_root
            .join(&canonical_storage_dir)
            .to_string_lossy()
            .to_string(),
        image_path: albums_root
            .join(&canonical_storage_dir)
            .join("images")
            .to_string_lossy()
            .to_string(),
        year: cli.start_year.to_string(),
        ..Default::default()
    };

    // Build base URL
    progress.set_message(&format!(
        "🔗 Building {} URL...",
        if source == "us1847" {
            "1847US"
        } else {
            "StampWorld"
        }
    ));
    let base_url = if let Some(b) = &cli.base_url {
        b.clone()
    } else if source == "us1847" {
        // For 1847us.com, require explicit base_url since each series has its own URL
        progress.finish_with_error("Missing base URL for 1847US scraping");
        eprintln!("For 1847US scraping, you must provide the specific series URL using --base-url");
        eprintln!("Examples:");
        eprintln!("  --base-url 'https://1847us.com/byyear/1955-year/'");
        eprintln!("  --base-url 'https://1847us.com/1975identifier/'");
        return Err("Missing base URL for 1847US scraping".into());
    } else {
        // StampWorld URL construction logic...
        // Allow users to provide explicit overrides via `slug_overrides.toml`.
        // This file (looked up like `config.toml`) may contain a table
        // `[slug_overrides]` mapping the provided site_name to a canonical
        // StampWorld slug (which may contain '!' or other punctuation).
        if let Some(url) = &cli.stampworld_country_url {
            crate::stampworld::country_url::listing_url_from_country_url(
                url,
                cli.start_year,
                cli.end_year,
            )?
        } else {
            let overrides = crate::config::try_load_slug_overrides("slug_overrides.toml")?;
            crate::stampworld::country_url::listing_url(
                &site_name,
                cli.start_year,
                cli.end_year,
                &overrides,
            )
        }
    };
    // Load full config (so flag/wiki toggles are available)
    progress.set_message("⚙️ Loading configuration file...");
    let cfg_file = crate::config::load_config("config.toml");

    // Keep Colnect inbox locations ready during StampWorld runs so follow-up
    // Colnect imports can drop files into known paths without manual setup.
    let default_colnect_inbox = albums_root
        .join(&canonical_storage_dir)
        .join("colnect")
        .to_string_lossy()
        .to_string();
    if let Some(configured_inbox) = cfg_file.effective_colnect_inbox_path() {
        let configured_path = std::path::Path::new(configured_inbox);
        if !configured_path.exists() {
            std::fs::create_dir_all(configured_path)?;
            info!(
                "Created configured Colnect inbox directory: {}",
                configured_path.display()
            );
        }
    }
    let default_path = std::path::Path::new(&default_colnect_inbox);
    let configured_matches_default = cfg_file
        .effective_colnect_inbox_path()
        .map(|p| {
            std::path::Path::new(p).to_string_lossy().to_lowercase()
                == default_path.to_string_lossy().to_lowercase()
        })
        .unwrap_or(false);
    if !configured_matches_default && !default_path.exists() {
        std::fs::create_dir_all(default_path)?;
        info!(
            "Created default Colnect inbox directory: {}",
            default_path.display()
        );
    }

    // Compose the DB path early and set it for the collector so both scraper
    // and generator operate on the same DB file under Albums/{Album}/{Album}.db.
    progress.set_message("💾 Setting up database path...");
    let db_path = format!(
        "{}/{}.db",
        cfg.album_path,
        canonical_storage_dir.replace('/', "-")
    );
    crate::file_utils::set_db_path_from_cli(&db_path);
    // Propagate the CLI overwrite flag into global state so generators
    // can create backups when the user explicitly requested overwrites.
    crate::file_utils::set_overwrite_album_from_cli(cli.overwrite_album);
    progress.set_message(&format!("Stamp Database path set to {}", db_path));

    progress.set_message(&format!("🌐 Starting data collection from: {}", base_url));
    let pages = if source == "us1847" {
        // For 1847us.com, we process a single URL directly
        // Initialize DB
        let conn = match crate::db_utils::init_db(&db_path) {
            Ok(c) => c,
            Err(e) => {
                error!("Failed to initialize DB {}: {}", db_path, e);
                return Err(e.into());
            }
        };

        // reqwest::blocking owns an internal Tokio runtime and panics if it is
        // created or dropped inside an async task, so run the whole blocking
        // scrape on a dedicated OS thread.
        let opts = crate::us1847::collector::Us1847PageOptions {
            site_name: &site_name,
            start_year: cli.start_year,
            end_year: cli.end_year,
            image_path: &cfg.image_path,
            overwrite_images: cli.overwrite_images,
        };
        let base_url_ref = base_url.as_str();
        let scrape_result: Result<usize, String> = std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    let client = reqwest::blocking::Client::builder()
                        .timeout(std::time::Duration::from_secs(60))
                        .build()
                        .map_err(|e| format!("Failed to build reqwest client: {}", e))?;
                    crate::us1847::collector::process_1847us_page(
                        &client,
                        &conn,
                        base_url_ref,
                        &opts,
                    )
                    .map_err(|e| e.to_string())
                })
                .join()
                .unwrap_or_else(|_| Err("1847us scrape thread panicked".to_string()))
        });
        match scrape_result.map_err(Box::<dyn std::error::Error>::from) {
            Ok(stamp_count) => {
                progress.set_message(&format!(
                    "✅ 1847US scraping complete! Found {} stamps.",
                    stamp_count
                ));
                Ok(vec![format!(
                    "Processed {} stamps from {}",
                    stamp_count, base_url
                )])
            }
            Err(e) => {
                error!("Failed to process 1847us page {}: {}", base_url, e);
                Err(e)
            }
        }
    } else {
        // Call StampWorld collector
        cfg.collect_stampworld_data(
            crate::commands_file_generator::generator::CollectStampworldCallParams {
                base_url: &base_url,
                overwrite_images: cli.overwrite_images,
                page_callback: None::<&dyn Fn(usize)>,
                max_pages: cli.max_pages,
                stop_after_no_hits: cli.stop_after_no_hits,
                start_year: cli.start_year,
                end_year: cli.end_year,
            },
        )
        .await
    };
    match pages {
        Ok(pages) => {
            progress.set_message(&format!(
                "✅ Scraping complete! Found {} new stamp entries from web page(s).",
                pages.len()
            ));

            // If no pages/stamps were found, optionally try to ingest cached
            // Wikipedia/Grokipedia content into the album DB so the first
            // generation can produce something usable. This implements the
            // "Wikipedia-as-fallback" behavior: only run when the collector
            // returned zero results.
            if pages.is_empty() {
                let fetch_wiki = cfg_file
                    .fetch_wikipedia
                    .unwrap_or_else(|| cfg_file.include_wikipedia_content.unwrap_or(false));
                if fetch_wiki {
                    progress.set_message("ℹ️ No stamps found in scraping; attempting Wikipedia->DB ingest fallback...");
                    let cache_db_path = cfg_file
                        .wikipedia_cache_db_path
                        .as_deref()
                        .unwrap_or("wikipedia_cache.db");
                    if cfg_file.wikipedia_ingest_enabled() {
                        match crate::wikipedia::ingest_wikipedia_to_db(
                            &site_name,
                            cache_db_path,
                            &db_path,
                            cfg_file.effective_wikipedia_ingest_max_entries(),
                            cfg_file.effective_wikipedia_ingest_series_prefix(),
                        ) {
                            Ok(inserted) => {
                                progress.set_message(&format!(
                                    "🔁 Wikipedia ingest inserted {} placeholder rows",
                                    inserted
                                ));
                            }
                            Err(e) => {
                                progress.set_message("⚠️ Wikipedia ingest failed");
                                eprintln!("Wikipedia ingest error: {}", e);
                            }
                        }
                    } else {
                        progress.set_message(
                            "ℹ️ Wikipedia fallback ingest disabled by config (wikipedia_ingest_enable=false).",
                        );
                    }
                }
            }

            // After scraping, generate album output from the same DB
            // Open the DB that the collector used and call the conn-taking API so
            // both scraper and generator share the same connection lifecycle.
            progress.set_message("🔗 Opening database for album generation...");
            match crate::db_utils::init_db(&db_path) {
                Ok(conn) => {
                    // Attempt to copy a flag into the album images dir if enabled in config
                    let print_flag = cfg_file.print_flag_cover.unwrap_or(true);
                    if print_flag {
                        progress.set_message("🏳️ Downloading country flag...");
                        let album_images = cfg.image_path.clone();
                        match crate::flagdb::copy_flag_for_album(&site_name, &album_images, "w320")
                            .await
                        {
                            Ok(p) => info!("Copied flag into album images: {}", p),
                            Err(e) => info!(
                                "No flag found for '{}' or download failed; continuing. error={}",
                                site_name, e
                            ),
                        }
                    }
                    // Optional: fetch Wikipedia summary if requested by config
                    let fetch_wiki = cfg_file
                        .fetch_wikipedia
                        .unwrap_or_else(|| cfg_file.include_wikipedia_content.unwrap_or(false));
                    if fetch_wiki {
                        progress.set_message("📚 Fetching Wikipedia content...");
                        let cache_db_path = cfg_file
                            .wikipedia_cache_db_path
                            .as_deref()
                            .unwrap_or("wikipedia_cache.db");
                        let fetcher = crate::stampworld::fetch::ReqwestFetcher::new_for_api();
                        match crate::wikipedia::fetch_and_cache_content(
                            &site_name,
                            cache_db_path,
                            &fetcher,
                        )
                        .await
                        {
                            Ok(_) => info!(
                                "✅ Successfully cached Wikipedia content for '{}'",
                                site_name
                            ),
                            Err(e) => {
                                info!("❌ Wikipedia fetch failed for {}: {}", site_name, e);
                                // Log the full error for debugging
                                error!("Wikipedia fetch error details: {:?}", e);
                            }
                        }
                    }

                    // Ingest Colnect CSV if provided
                    if let Some(csv_path) = &cli.colnect_csv {
                        progress.set_message(&format!("📥 Ingesting Colnect CSV: {}", csv_path));
                        match crate::colnect::parser::parse_csv(csv_path) {
                            Ok(stamps) => {
                                let default_catalog_code =
                                    crate::config::load_config("config.toml")
                                        .effective_default_catalog_code();
                                match crate::colnect::ingest::ingest_colnect_data_with_default_catalog(
                                    &conn,
                                    &stamps,
                                    &default_catalog_code,
                                ) {
                                    Ok(_) => info!("✅ Successfully ingested Colnect data"),
                                    Err(e) => error!("❌ Failed to ingest Colnect data: {}", e),
                                }
                            }
                            Err(e) => error!("❌ Failed to parse Colnect CSV: {}", e),
                        }

                        info!(
                            "Review-first mode enabled: Colnect ingest kept in colnect_stamps only"
                        );
                    }

                    progress.set_message(&format!(
                        "📖 Generating album output for: {}",
                        canonical_storage_dir
                    ));
                    let album_dir = std::path::Path::new(&db_path)
                        .parent()
                        .map(std::path::Path::to_path_buf)
                        .unwrap_or_else(|| std::path::PathBuf::from("."));
                    let artifacts =
                        crate::config::with_album_config_override_async(&album_dir, || {
                            crate::album_globals::generate_album_output_conn_with_pdf_override(
                                &conn,
                                &canonical_storage_dir,
                                None::<fn(usize)>,
                                Some(cli.start_year),
                                Some(cli.end_year),
                                None,
                            )
                        })
                        .await;

                    if let Some(reason) = artifacts.pdf_failure_reason {
                        progress.finish_with_error(&format!(
                            "Album text generated: {}. PDF generation failed: {}",
                            artifacts.output_txt_path.display(),
                            reason,
                        ));
                        return Err(reason.into());
                    }
                    // Use the same final success wording as database mode so
                    // parity tests see identical output. When running with a
                    // local `--source-file` the `ProgressIndicator` is
                    // disabled, so explicitly print the final line to stdout
                    // to match the database-only run.
                    let final_msg = format!(
                        "Album '{}' generated successfully! 📄 File: {}",
                        canonical_storage_dir,
                        artifacts.output_txt_path.display()
                    );
                    if using_extract_file {
                        println!("✅ {}", final_msg);
                    } else {
                        progress.finish_with_message(&final_msg);
                    }
                }
                Err(e) => {
                    progress.finish_with_error(&format!("Database connection failed: {}", e));
                    eprintln!(
                        "Failed to open database for generation '{}': {}",
                        db_path, e
                    );
                    return Err(e.into());
                }
            }
        }
        Err(e) => {
            progress.finish_with_error(&format!("Data collection failed: {}", e));
            eprintln!("Failed to collect stampworld data: {}", e);
            return Err(e);
        }
    }

    Ok(())
}
