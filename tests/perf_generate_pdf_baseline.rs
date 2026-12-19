use stamp_album_gen2::album_globals::generate_album_output_conn_with_pdf_override_and_format;
use stamp_album_gen2::album_globals::selection::colnect_pdf_options;
use stamp_album_gen2::db_utils::{StampInsert, init_db, insert_stamp_from_struct};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn init_timing_logger() {
    let _ = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(
            "warn,stamp_album_gen2::album_globals::generator::page_gen=info,stamp_album_gen2::native_pdf::albumeasy=info",
        ),
    )
    .is_test(false)
    .try_init();
}

fn populate_synthetic_album(
    album_dir: &Path,
    album_name: &str,
    series_count: usize,
    stamps_per_series: usize,
) -> (PathBuf, rusqlite::Connection) {
    let images_dir = album_dir.join("images");
    fs::create_dir_all(&images_dir).expect("create images dir");

    let mut sample_paths = Vec::new();
    for idx in 0..10 {
        let fname = format!("sample_{idx}.jpg");
        let path = images_dir.join(&fname);
        let img = image::RgbImage::from_pixel(
            240,
            300,
            image::Rgb([(40 + idx * 18) as u8, (90 + idx * 10) as u8, 160]),
        );
        img.save(&path).expect("save sample jpg");
        sample_paths.push(path);
    }

    let db_path = album_dir.join(format!("{album_name}.db"));
    let db_str = db_path.to_string_lossy().to_string();
    let conn = init_db(&db_str).expect("init synthetic db");

    // Disable cover page network fetches for deterministic synthetic benchmarks.
    let album_cfg = album_dir.join("config.toml");
    fs::write(
        &album_cfg,
        "[album]\nprint_flag_cover = false\ninclude_wikipedia_content = false\n\n[runtime]\npdf_renderer = \"native_pdf\"\n",
    )
    .expect("write album config.toml");

    {
        let tx = conn.unchecked_transaction().expect("begin tx");
        for s_idx in 0..series_count {
            let year = 1950 + (s_idx / 2) as i32;
            let series = format!("Series {:03} — Commemorative ½ Issue ({year})", s_idx + 1);
            for k in 0..stamps_per_series {
                let global_idx = s_idx * stamps_per_series + k;
                let has_image = !global_idx.is_multiple_of(5);
                let img_rel = if has_image {
                    let unique_name = format!("stamp_{global_idx:04}.jpg");
                    let unique_path = images_dir.join(&unique_name);
                    let template = &sample_paths[global_idx % sample_paths.len()];
                    if fs::hard_link(template, &unique_path).is_err() {
                        fs::copy(template, &unique_path).expect("copy sample jpg");
                    }
                    format!("images/{unique_name}")
                } else {
                    String::new()
                };
                let si = StampInsert {
                    country: album_name.to_string(),
                    series: series.clone(),
                    year,
                    month: "May".to_string(),
                    month_num: "05".to_string(),
                    day: format!("{:02}", (k % 28) + 1),
                    sg_number: format!("{}", global_idx + 1),
                    type_: "Definitive".to_string(),
                    denomination: format!("{}½c", (k + 1) * 5),
                    color: "ultramarine & rose-carmine".to_string(),
                    description: format!(
                        "Engraved portrait of historical landmark #{global_idx} with perf 13½"
                    ),
                    stamps_issued: "100000".to_string(),
                    mint_condition: "1.25".to_string(),
                    unused: "".to_string(),
                    used: "0.45".to_string(),
                    letter_fdc: "".to_string(),
                    currency: "$".to_string(),
                    image_path: img_rel,
                    remote_image_url: String::new(),
                    original_image_url: String::new(),
                    watermark: "Crown CA".to_string(),
                    design: "A. Designer".to_string(),
                    engraving: "B. Engraver".to_string(),
                    perforation: "13½ x 14".to_string(),
                    context: String::new(),
                };
                insert_stamp_from_struct(&tx, &si).expect("insert stamp");
            }
        }
        tx.commit().expect("commit synthetic stamps");
    }

    (db_path, conn)
}

fn normalized_stampalbum_fingerprint(path: &Path) -> (usize, usize, u64) {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let content = fs::read_to_string(path).unwrap_or_default();
    let mut hasher = DefaultHasher::new();
    let mut line_count = 0usize;
    let mut stamp_lines = 0usize;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# Generated")
            || trimmed.starts_with("# Converted")
            || trimmed.starts_with("# Source:")
        {
            continue;
        }
        line.hash(&mut hasher);
        line_count += 1;
        if trimmed.starts_with("STAMP_ADD") {
            stamp_lines += 1;
        }
    }
    (line_count, stamp_lines, hasher.finish())
}

#[test]
fn pdf_generation_timing_smoke_test() {
    let dir = tempfile::tempdir().expect("tempdir");
    let album_name = "PerfSmoke";
    let album_dir = dir.path().join(album_name);
    fs::create_dir_all(&album_dir).expect("mkdir album");
    let (_db_path, conn) = populate_synthetic_album(&album_dir, album_name, 3, 4);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let artifacts = temp_env::with_var(
        "STAMP_ALBUMS_ROOT",
        Some(dir.path().to_string_lossy().as_ref()),
        || {
            rt.block_on(async {
                stamp_album_gen2::config::with_album_config_override_async(&album_dir, || async {
                    generate_album_output_conn_with_pdf_override_and_format(
                        &conn,
                        album_name,
                        None::<fn(usize)>,
                        None,
                        None,
                        Some(true),
                        true,
                    )
                    .await
                })
                .await
            })
        },
    );

    assert!(
        artifacts
            .generated_pdf_path
            .as_ref()
            .is_some_and(|p| p.exists()),
        "expected PDF to be generated: {:?}",
        artifacts.pdf_failure_reason
    );
    assert!(artifacts.output_txt_path.exists());
    assert!(artifacts.output_txt_path.starts_with(dir.path()));
}

#[test]
#[ignore = "Manual performance benchmark for Issue #204; run with --ignored --nocapture"]
fn benchmark_synthetic_600_stamp_album_pipeline() {
    init_timing_logger();

    let dir = tempfile::tempdir().expect("tempdir");
    let album_name = "PerfBench600";
    let album_dir = dir.path().join(album_name);
    fs::create_dir_all(&album_dir).expect("mkdir album");
    let (_db_path, conn) = populate_synthetic_album(&album_dir, album_name, 60, 10);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let (opts_ms, opts, gen_ms, artifacts, val_ms, pages) = temp_env::with_var(
        "STAMP_ALBUMS_ROOT",
        Some(dir.path().to_string_lossy().as_ref()),
        || {
            let t_opts = Instant::now();
            let opts = colnect_pdf_options(&conn).expect("colnect_pdf_options");
            let opts_ms = t_opts.elapsed().as_millis();

            let t_gen = Instant::now();
            let artifacts = rt.block_on(async {
                stamp_album_gen2::config::with_album_config_override_async(&album_dir, || async {
                    generate_album_output_conn_with_pdf_override_and_format(
                        &conn,
                        album_name,
                        None::<fn(usize)>,
                        None,
                        None,
                        Some(true),
                        true,
                    )
                    .await
                })
                .await
            });
            let gen_ms = t_gen.elapsed().as_millis();

            let sa_path = artifacts.output_txt_path.clone();
            let t_val = Instant::now();
            let pages = stamp_album_gen2::config::with_album_config_override(&album_dir, || {
                let cfg =
                    stamp_album_gen2::config::load_effective_native_pdf_config("config.toml").ok();
                stamp_album_gen2::native_pdf::albumeasy::validate_file_with_config(
                    &sa_path,
                    cfg.as_ref(),
                )
            })
            .expect("validate generated .stampalbum");
            let val_ms = t_val.elapsed().as_millis();
            (opts_ms, opts, gen_ms, artifacts, val_ms, pages)
        },
    );

    let sa_path = artifacts.output_txt_path.clone();
    let (lines, stamps, fp) = normalized_stampalbum_fingerprint(&sa_path);
    println!(
        "\n[BENCH][Synthetic-600] options={opts_ms}ms | generate+render={gen_ms}ms | validate_once={val_ms}ms | pages={pages} | stamps={stamps} | lines={lines} | emissions={} | fp={fp:#018x}\n",
        opts.emission.len()
    );
    assert!(
        artifacts
            .generated_pdf_path
            .as_ref()
            .is_some_and(|p| p.exists())
    );
    assert!(sa_path.starts_with(dir.path()));
    assert!(
        stamps >= 500,
        "expected >= 500 emitted stamps, got {stamps}"
    );
}

#[test]
#[ignore = "Real-album copy benchmark for Issue #204; set PERF_REAL_ALBUM_DIR=/path/to/Album"]
fn benchmark_real_album_copy() {
    init_timing_logger();

    let src_dir =
        PathBuf::from(std::env::var("PERF_REAL_ALBUM_DIR").unwrap_or_else(|_| {
            "/home/ray/Documents/StampAlbumGen2/Albums/Netherlands".to_string()
        }));
    assert!(
        src_dir.is_dir(),
        "Reference album dir not found: {}",
        src_dir.display()
    );
    let album_name = src_dir
        .file_name()
        .and_then(|n| n.to_str())
        .expect("album dir name")
        .to_string();

    let tmp = tempfile::tempdir().expect("tempdir");
    let dst_dir = tmp.path().join(&album_name);
    fs::create_dir_all(&dst_dir).expect("mkdir dst");

    let mut db_dst: Option<PathBuf> = None;
    for entry in fs::read_dir(&src_dir).expect("read src dir") {
        let entry = entry.expect("entry");
        let p = entry.path();
        if p.is_file() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("db") {
                let target = dst_dir.join(name);
                fs::copy(&p, &target).expect("copy db");
                if db_dst.is_none() || name.eq_ignore_ascii_case(&format!("{album_name}.db")) {
                    db_dst = Some(target);
                }
            } else if name.eq_ignore_ascii_case("config.toml") {
                fs::copy(&p, dst_dir.join(name)).expect("copy album config.toml");
            }
        }
    }
    let src_imgs = src_dir.join("images");
    if src_imgs.is_dir() {
        let dst_imgs = dst_dir.join("images");
        fs::create_dir_all(&dst_imgs).expect("mkdir images");
        for entry in fs::read_dir(&src_imgs).expect("read images") {
            let entry = entry.expect("img entry");
            let p = entry.path();
            if p.is_file()
                && let Some(name) = p.file_name()
            {
                let _ = fs::copy(&p, dst_imgs.join(name));
            }
        }
    }

    let db_path = db_dst.expect("no .db file found in reference album");
    let conn = init_db(&db_path.to_string_lossy()).expect("open copied db");

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let (opts_ms, opts, gen_ms, artifacts, val_ms, pages) = temp_env::with_var(
        "STAMP_ALBUMS_ROOT",
        Some(tmp.path().to_string_lossy().as_ref()),
        || {
            let t_opts = Instant::now();
            let opts = colnect_pdf_options(&conn).expect("colnect_pdf_options");
            let opts_ms = t_opts.elapsed().as_millis();

            let t_gen = Instant::now();
            let artifacts = rt.block_on(async {
                stamp_album_gen2::config::with_album_config_override_async(&dst_dir, || async {
                    generate_album_output_conn_with_pdf_override_and_format(
                        &conn,
                        &album_name,
                        None::<fn(usize)>,
                        None,
                        None,
                        Some(true),
                        true,
                    )
                    .await
                })
                .await
            });
            let gen_ms = t_gen.elapsed().as_millis();

            let sa_path = artifacts.output_txt_path.clone();
            let t_val = Instant::now();
            let pages = stamp_album_gen2::config::with_album_config_override(&dst_dir, || {
                let cfg =
                    stamp_album_gen2::config::load_effective_native_pdf_config("config.toml").ok();
                stamp_album_gen2::native_pdf::albumeasy::validate_file_with_config(
                    &sa_path,
                    cfg.as_ref(),
                )
            })
            .expect("validate real album .stampalbum");
            let val_ms = t_val.elapsed().as_millis();
            (opts_ms, opts, gen_ms, artifacts, val_ms, pages)
        },
    );

    let sa_path = artifacts.output_txt_path.clone();
    let (lines, stamps, fp) = normalized_stampalbum_fingerprint(&sa_path);
    println!(
        "\n[BENCH][Real:{album_name}] options={opts_ms}ms | generate+render={gen_ms}ms | validate_once={val_ms}ms | pages={pages} | stamps={stamps} | lines={lines} | emissions={} | fp={fp:#018x}\n",
        opts.emission.len()
    );
    assert!(
        artifacts
            .generated_pdf_path
            .as_ref()
            .is_some_and(|p| p.exists())
    );
    assert!(sa_path.starts_with(tmp.path()));
}
