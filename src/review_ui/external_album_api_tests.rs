use super::*;

#[test]
fn external_album_query_decodes_names_without_interpreting_paths() {
    assert_eq!(
        parameter("/load?name=Brazil%20Album", "name").expect("name"),
        "Brazil Album"
    );
    assert!(parameter("/load", "name").is_err());
}

#[test]
fn external_album_image_upload_preserves_original_and_rejects_invalid_data() {
    let directory = tempfile::tempdir().expect("album folder");
    let original = directory.path().join("Images");
    fs::create_dir(&original).expect("original images");
    fs::write(original.join("original.jpg"), b"original").expect("original file");
    let png = image::DynamicImage::new_rgb8(2, 2);
    let mut encoded = std::io::Cursor::new(Vec::new());
    png.write_to(&mut encoded, image::ImageFormat::Png)
        .expect("PNG");
    let data = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(encoded.into_inner())
    );
    let path = store_image(directory.path(), &data).expect("upload");
    assert!(directory.path().join(path).is_file());
    assert_eq!(
        fs::read(original.join("original.jpg")).expect("original"),
        b"original"
    );
    assert!(store_image(directory.path(), "data:image/svg+xml;base64,AA==").is_err());
    assert!(store_image(directory.path(), "data:image/png;base64,AA==").is_err());
}

#[test]
fn external_album_image_upload_rejects_case_collision() {
    let directory = tempfile::tempdir().expect("album folder");
    fs::create_dir(directory.path().join("Imported-Assets")).expect("existing case");
    let mut encoded = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(1, 1)
        .write_to(&mut encoded, image::ImageFormat::Png)
        .expect("PNG");
    let data = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(encoded.into_inner())
    );
    assert!(
        store_image(directory.path(), &data)
            .expect_err("case conflict")
            .contains("capitalization")
    );
}

#[test]
fn external_album_inspect_endpoint_reports_sample_and_rejects_cross_origin() {
    let server = Server::http("127.0.0.1:0").expect("test server");
    let address = server.server_addr().to_ip().expect("IP");
    let worker = thread::spawn(move || {
        for request in server.incoming_requests().take(3) {
            assert!(handle(request).is_none());
        }
    });
    let client = reqwest::blocking::Client::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Brazil");
    // The user's album is optional outside this development checkout.
    let folder = tempfile::tempdir().expect("source fixture");
    let fixture = if source.is_dir() {
        source
    } else {
        fs::write(
            folder.path().join("album.txt"),
            "PAGE_START\nPAGE_TEXT_CENTRE (HN 12 \"Example\")\n",
        )
        .expect("source");
        folder.path().to_path_buf()
    };
    let entry = if fixture.join("Brazil.txt").exists() {
        "Brazil.txt"
    } else {
        "album.txt"
    };
    let response = client
        .post(format!("http://{address}{PREFIX}inspect"))
        .json(&json!({"source": fixture, "entry": entry}))
        .send()
        .expect("inspect");
    assert_eq!(response.status().as_u16(), 200);
    let data: Value = response.json().expect("inspection");
    assert_eq!(data["ok"], true);
    if entry == "Brazil.txt" {
        assert_eq!(data["inspection"]["pages"], 85);
        assert_eq!(data["inspection"]["placements"], 655);
        assert_eq!(data["inspection"]["unique_images"], 649);
    }
    let response = client
        .post(format!("http://{address}{PREFIX}inspect"))
        .header("Origin", "https://unrelated.example")
        .json(&json!({"source": fixture, "entry": entry}))
        .send()
        .expect("cross origin");
    assert_eq!(response.status().as_u16(), 403);
    let response = client
        .post(format!("http://{address}{PREFIX}inspect"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("invalid request");
    assert_eq!(response.status().as_u16(), 400);
    worker.join().expect("API worker");
}

#[test]
fn renderer_inside_album_scope_respects_album_local_override() {
    let dir = tempfile::tempdir().expect("album override dir");
    std::fs::write(
        dir.path().join("config.toml"),
        "[runtime]\npdf_renderer = \"albumeasy\"\nalbumeasy_cli_path = \"/custom/albumeasy\"\nalbumeasy_pdf_timeout_secs = 42\n",
    )
    .expect("write album config override");

    let (cli, timeout) = crate::config::with_album_config_override(dir.path(), renderer)
        .expect("resolve renderer inside album override");
    assert_eq!(cli, "/custom/albumeasy");
    assert_eq!(timeout, Duration::from_secs(42));
}
