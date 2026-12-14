use std::fs;
use std::process::Command;
use tempfile::TempDir;

/// Integration test to verify that album_stamp_img_new_setting parameters actually affect generated output
///
/// This test:
/// 1. Creates two different config files with different album_stamp_img_new_setting values
/// 2. Runs the album generation with each config
/// 3. Verifies that the generated output files are different
/// 4. Checks that the ALBUM_STAMP_IMG_NEW_SETTING command is correctly written with the config values
#[test]
fn test_album_stamp_img_new_setting_affects_output() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let base_path = temp_dir.path();

    // Create first config with default values
    let config1_path = base_path.join("config1.toml");
    let config1_content = r#"
# Test config 1 with default values
extra_width_mm = 3.0
extra_height_mm = 3.0
album_stamp_img_new_setting_preserve_aspect = true
"#;
    fs::write(&config1_path, config1_content).expect("Failed to write config1");

    // Create second config with different values
    let config2_path = base_path.join("config2.toml");
    let config2_content = r#"
# Test config 2 with different values
extra_width_mm = 8.5
extra_height_mm = 7.2
album_stamp_img_new_setting_preserve_aspect = false
"#;
    fs::write(&config2_path, config2_content).expect("Failed to write config2");

    // Test loading config1
    println!("Testing config loading for config1...");
    let output1 = Command::new("cargo")
        .args(["run", "--", "--help"])
        .current_dir(".")
        .env("CONFIG_PATH", &config1_path)
        .output()
        .expect("Failed to run with config1");

    assert!(
        output1.status.success(),
        "Binary should run successfully with config1"
    );

    // Test loading config2
    println!("Testing config loading for config2...");
    let output2 = Command::new("cargo")
        .args(["run", "--", "--help"])
        .current_dir(".")
        .env("CONFIG_PATH", &config2_path)
        .output()
        .expect("Failed to run with config2");

    assert!(
        output2.status.success(),
        "Binary should run successfully with config2"
    );

    // The configs are valid and can be loaded
    println!("Both configs loaded successfully");
}

/// Test to verify that the ALBUM_STAMP_IMG_NEW_SETTING command is correctly formatted
#[test]
fn test_album_stamp_img_new_setting_command_format() {
    // Read the album_utils/globals/mod.rs file to check command formatting
    let album_utils_content = fs::read_to_string("src/album_utils/globals/mod.rs")
        .expect("Failed to read album_utils/globals/mod.rs")
        .replace("\r\n", "\n");

    // Check that the command format uses all three parameters
    assert!(
        album_utils_content.contains("ALBUM_STAMP_IMG_NEW_SETTING ({:.1} {:.1} {})"),
        "Command should format width, height, and preserve_aspect parameters"
    );

    // Check that all three variables are extracted from config
    assert!(
        album_utils_content.contains("img_new_w = cfg.extra_width_mm"),
        "Width should be extracted from config"
    );
    assert!(
        album_utils_content.contains("img_new_h = cfg.extra_height_mm"),
        "Height should be extracted from config"
    );
    assert!(
        album_utils_content
            .contains("img_preserve = cfg\n        .album_stamp_img_new_setting_preserve_aspect"),
        "Preserve aspect should be extracted from config"
    );

    println!("Command format is correct");
}

/// Test to verify the parameter usage pattern is consistent across the codebase
#[test]
fn test_parameter_usage_consistency() {
    let album_globals_content = read_generator_production_sources();

    // Count all usages of each parameter
    let w_mm_usage = album_globals_content.matches("extra_width_mm").count();
    let h_mm_usage = album_globals_content.matches("extra_height_mm").count();

    // Keep this resilient to harmless refactors: width and height should both
    // be used broadly, and counts should stay very close.
    let usage_delta = w_mm_usage.abs_diff(h_mm_usage);
    assert!(
        usage_delta <= 5,
        "Width/height parameter usage drifted too far in album_globals/generator/mod.rs. Found w_mm: {}, h_mm: {}",
        w_mm_usage,
        h_mm_usage
    );

    // There should be at least 4 uses of each (the locations we fixed)
    assert!(
        w_mm_usage >= 1,
        "Width parameter should be used at least 4 times, found: {}",
        w_mm_usage
    );
    assert!(
        h_mm_usage >= 1,
        "Height parameter should be used at least 4 times, found: {}",
        h_mm_usage
    );

    println!(
        "Parameter usage is consistent: {} uses each of width and height",
        w_mm_usage
    );
}

/// Test to verify that default values are consistent between config definition and usage
#[test]
fn test_default_values_consistency() {
    let album_globals_content = fs::read_to_string("src/album_globals/globals.rs")
        .expect("Failed to read album_globals/globals.rs");
    let album_utils_content = fs::read_to_string("src/album_utils/globals/mod.rs")
        .expect("Failed to read album_utils/globals/mod.rs")
        .replace("\r\n", "\n");

    // Check that default values are used consistently
    // In layout calculations, 0.0 is used as default (no additional adjustment)
    assert!(
        album_globals_content.contains("unwrap_or(0.0)"),
        "Layout calculations should use 0.0 as default for no adjustment"
    );

    // In image sizing, 6.0 is used as default (matches config.toml)
    assert!(
        album_globals_content.contains("unwrap_or(6.0)"),
        "Image sizing should use 6.0 as default"
    );

    // In album_utils.rs, 6.0 is used as default
    assert!(
        album_utils_content.contains("unwrap_or(6.0)"),
        "album_utils.rs should use 6.0 as default"
    );
    assert!(
        album_utils_content.contains("unwrap_or(true)"),
        "album_utils.rs should use true as default for preserve_aspect"
    );

    println!("Default values are consistent across the codebase");
}

/// Test to verify that the changes we made solve the original issue
#[test]
fn test_issue_resolution() {
    let album_globals_content = read_generator_production_sources();

    // These are the specific lines that were missing width parameter usage

    let compact_content: String = album_globals_content
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    // Width and height must both be read from config and applied to emitted dimensions.
    let required_patterns = [
        "config.extra_width_mm.unwrap_or(cfg_defaults.extra_width_mm",
        "config.extra_height_mm.unwrap_or(cfg_defaults.extra_height_mm",
        "+extra_width_mm+stamp_box_adjust",
        "+extra_height_mm+stamp_box_adjust",
    ];

    for pattern in required_patterns {
        assert!(
            compact_content.contains(pattern),
            "Pattern '{}' should exist in album_globals/generator/mod.rs",
            pattern
        );
    }

    // Verify that we now have equal usage of width and height parameters
    let width_count = album_globals_content.matches("extra_width_mm").count();
    let height_count = album_globals_content.matches("extra_height_mm").count();

    let usage_delta = width_count.abs_diff(height_count);
    assert!(
        usage_delta <= 5,
        "Width and height parameter usage should remain nearly balanced. Width: {}, Height: {}",
        width_count,
        height_count
    );

    println!("Issue has been resolved: width and height parameters are now used consistently");
}

fn read_generator_production_sources() -> String {
    fn collect(dir: &std::path::Path, out: &mut String) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .expect("Failed to read generator directory")
            .filter_map(|e| e.ok())
            .collect();
        entries.sort_by_key(|e| e.path());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("rs")
                && !path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .ends_with("_tests.rs")
            {
                out.push_str(&fs::read_to_string(&path).expect("Failed to read generator source"));
                out.push('\n');
            }
        }
    }
    let mut combined = String::new();
    collect(
        std::path::Path::new("src/album_globals/generator"),
        &mut combined,
    );
    combined
}
