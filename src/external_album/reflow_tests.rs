use super::*;
use crate::external_album::Argument;

fn cmd(name: &str, args: &[&str], source_line: usize) -> LayoutCommand {
    LayoutCommand {
        name: name.to_string(),
        args: args
            .iter()
            .map(|v| Argument {
                value: (*v).to_string(),
                quoted: false,
            })
            .collect(),
        source_line,
    }
}

#[test]
fn odd_pages_use_base_margins_even_when_even_margins_appear_later() {
    // Base margins give usable width = 200 - 10 - 10 - 2*2 = 176 mm.
    // Even margins (declared later) give usable width = 200 - 60 - 60 - 2*2 = 76 mm.
    let globals = vec![
        cmd("ALBUM_PAGES_SIZE", &["200", "280"], 1),
        cmd("ALBUM_PAGES_MARGINS", &["10", "10", "10", "10"], 2),
        cmd("ALBUM_PAGES_MARGINSE", &["60", "60", "10", "10"], 3),
        cmd("ALBUM_PAGES_SPACING", &["2", "4"], 4),
    ];

    let wide_stamp_commands = || {
        vec![
            cmd("ROW_START_FS", &["HN", "6", "0.1", "4"], 10),
            cmd("STAMP_ADD_IMG", &["100", "30", "a.png", "", "", ""], 11),
        ]
    };

    // Odd page (page 1) must use base margins (176 mm usable width) -> 100 mm stamp fits!
    let odd_page = LayoutPage {
        index: 1,
        commands: wide_stamp_commands(),
    };
    let reflowed_odd = reflow(&globals, odd_page).expect("odd page must use base margins");
    assert_eq!(reflowed_odd.commands.len(), 2);

    // Even page (page 2) must use even margins (76 mm usable width) -> 100 mm stamp overflows!
    let even_page = LayoutPage {
        index: 2,
        commands: wide_stamp_commands(),
    };
    let even_err = reflow(&globals, even_page).expect_err("even page must use even margins");
    assert!(even_err.contains("Overflow on page 2"));
}
