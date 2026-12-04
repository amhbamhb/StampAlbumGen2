use super::*;

#[test]
fn parse_named_colours() {
    let black = Color::parse("black").unwrap();
    assert_eq!(black.rgb_u8(), [0, 0, 0]);
    assert_eq!(black.to_hex(), "#000000");

    let navy = Color::parse("NAVY").unwrap();
    assert_eq!(navy.rgb_u8(), [0, 0, 128]);

    let darkred = Color::parse("DarkRed").unwrap();
    assert_eq!(darkred.rgb_u8(), [139, 0, 0]);
}

#[test]
fn parse_hex_colours() {
    let c1 = Color::parse("#1E4A7A").unwrap();
    assert_eq!(c1.rgb_u8(), [0x1E, 0x4A, 0x7A]);
    assert_eq!(c1.to_hex(), "#1E4A7A");

    let c2 = Color::parse("#1e4a7a").unwrap();
    assert_eq!(c2, c1);

    let c3 = Color::parse("#F80").unwrap();
    assert_eq!(c3.rgb_u8(), [0xFF, 0x88, 0x00]);
    assert_eq!(c3.to_hex(), "#FF8800");

    // Bare hex without '#'
    let c4 = Color::parse("1E4A7A").unwrap();
    assert_eq!(c4, c1);

    let c5 = Color::parse("F80").unwrap();
    assert_eq!(c5, c3);

    // Quoted hex
    let c6 = Color::parse("\"#1E4A7A\"").unwrap();
    assert_eq!(c6, c1);
}

#[test]
fn parse_rgb_function() {
    let c1 = Color::parse("rgb(30, 74, 122)").unwrap();
    assert_eq!(c1.rgb_u8(), [30, 74, 122]);

    let c2 = Color::parse("rgb(100%, 0%, 0%)").unwrap();
    assert_eq!(c2.rgb_u8(), [255, 0, 0]);

    let c3 = Color::parse("\"rgb(0, 128, 255)\"").unwrap();
    assert_eq!(c3.rgb_u8(), [0, 128, 255]);
}

#[test]
fn parse_rejections() {
    assert!(Color::parse("").is_err());
    assert!(Color::parse("none").is_err());
    assert!(Color::parse("transparent").is_err());
    assert!(Color::parse("#GG00FF").is_err());
    assert!(Color::parse("#12").is_err());
    assert!(Color::parse("#12345").is_err());
    assert!(Color::parse("rgba(0, 0, 0, 0.5)").is_err());
    assert!(Color::parse("#1E4A7A80").is_err());
}

#[test]
fn strict_named_rejects_hex_and_rgb() {
    assert!(Color::parse_strict_named("black").is_ok());
    assert!(Color::parse_strict_named("navy").is_ok());
    assert!(Color::parse_strict_named("#1E4A7A").is_err());
    assert!(Color::parse_strict_named("#F80").is_err());
    assert!(Color::parse_strict_named("rgb(0,0,0)").is_err());
}
