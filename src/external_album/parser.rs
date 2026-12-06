use super::{Argument, LayoutCommand, LayoutPage, Result};

fn numeric(command: &LayoutCommand, index: usize, positive: bool) -> Result<f64> {
    let argument = command.args.get(index).ok_or("Missing numeric argument")?;
    let value = argument
        .value
        .parse::<f64>()
        .map_err(|_| format!("{} argument {} must be numeric", command.name, index + 1))?;
    if argument.quoted || !value.is_finite() || (positive && value <= 0.0) {
        return Err(format!(
            "{} argument {} has an invalid numeric value",
            command.name,
            index + 1
        ));
    }
    Ok(value)
}

pub(super) fn number(command: &LayoutCommand, index: usize) -> Result<f64> {
    numeric(command, index, false)
}

pub(super) fn validate(command: &LayoutCommand) -> Result<()> {
    let (min, max, numbers, strings): (usize, usize, &[usize], &[usize]) =
        match command.name.as_str() {
            "STAMPALBUM" => (1, 1, &[], &[]),
            "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => (2, 2, &[0, 1], &[]),
            "ALBUM_PAGES_MARGINS"
            | "ALBUM_PAGES_MARGINSE"
            | "NATIVE_PAGES_MARGINS"
            | "NATIVE_PAGE_MARGINS"
            | "NATIVE_PAGES_MARGINSE"
            | "NATIVE_PAGE_MARGINSE" => (4, 4, &[0, 1, 2, 3], &[]),
            "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                (3, 4, &[0, 1, 2, 3], &[])
            }
            "ALBUM_PAGES_SPACING" | "NATIVE_PAGES_SPACING" | "NATIVE_PAGE_SPACING" => {
                (2, 2, &[0, 1], &[])
            }
            "ALBUM_PAGES_TITLE" => (3, 4, &[1], &[2]),
            "ALBUM_PAGES_NUMBER" | "ALBUM_PAGES_FOOTER_NUMBER" | "ALBUM_PAGES_HEADER_NUMBER" => {
                (3, 6, &[1, 3], &[4, 5])
            }
            "ALBUM_PAGES_HEADER" => (4, 4, &[1], &[3]),
            "ALBUM_PAGES_HEADER_PAD" | "ALBUM_PAGES_FOOTER_PAD" | "ALBUM_PAGES_MARGIN_TXT_PAD" => {
                (1, 4, &[0], &[])
            }
            "ALBUM_PAGES_MARGIN_TXT" => (4, 6, &[1], &[3]),
            "ALBUM_PAGES_CROP_MARKS"
            | "NATIVE_PAGES_CROP_MARKS"
            | "NATIVE_PAGE_CROP_MARKS"
            | "ALBUM_PAGES_DECORATIVE_BORDER"
            | "NATIVE_PAGE_DECORATIVE_BORDER"
            | "ALBUM_AUTHOR"
            | "ALBUM_TITLE" => (0, 12, &[], &[]),
            "STAMP_BOXES_SIZE_ADJUST" => (1, 1, &[0], &[]),
            "ALBUM_STAMP_IMG_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING_PCNT" => (1, 3, &[0, 1], &[]),
            "ALBUM_STAMP_IMG_ASPECT_RATIO" => (1, 1, &[], &[]),
            "ALBUM_STAMP_IMG_GREYSCALE_ON"
            | "ALBUM_STAMP_IMG_GRAYSCALE_ON"
            | "ALBUM_STAMP_IMG_GREYSCALE_OFF"
            | "ALBUM_STAMP_IMG_GRAYSCALE_OFF"
            | "ALBUM_STAMP_IMG_HIDE"
            | "ALBUM_STAMP_IMG_SHOW"
            | "ALBUM_STAMP_SETTINGS_SAVE"
            | "ALBUM_STAMP_SETTINGS_RESTORE"
            | "NATIVE_STAMP_SETTINGS_SAVE"
            | "NATIVE_STAMP_SETTINGS_RESTORE" => (0, 0, &[], &[]),
            "ROW_ALIGN_BOTTOM" | "ROW_ALIGN_TOP" | "ROW_ALIGN_MIDDLE" | "PAGE_START"
            | "NATIVE_PAGE_START" | "NATIVE_PAGE_BREAK" => (0, 0, &[], &[]),
            "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR" => (0, 10, &[], &[]),
            "PAGE_TEXT" | "PAGE_TEXT_CENTRE" | "PAGE_TEXT_RIGHT" => (3, 6, &[1, 3], &[2]),
            "PAGE_VSPACE" => (1, 1, &[0], &[]),
            "PAGE_RULE_H" => (1, 4, &[0], &[]),
            "TEXT_LINE_LEADING" => (1, 1, &[0], &[]),
            "ROW_START_ES" => (3, 3, &[1, 2], &[]),
            "ROW_START_JS" => (3, 3, &[1, 2], &[]),
            "ROW_START_FS" => (4, 4, &[1, 2, 3], &[]),
            "STAMP_ADD_IMG" => (6, 12, &[0, 1], &[2, 3, 4, 5]),
            "STAMP_ADD" => (0, 10, &[], &[]),
            "STAMP_ADD_BLANK" | "STAMP_ADD_BLANK_IMG" => (2, 10, &[0, 1], &[]),
            "STAMP_HEADING"
            | "STAMP_HEADING_VA"
            | "STAMP_HEADING_PADDING"
            | "NATIVE_STAMP_HEADING_PADDING"
            | "STAMP_FOOTER_TXT_ALIGN"
            | "NATIVE_STAMP_FOOTER_TEXT_ALIGN"
            | "STAMP_FOOTER_TXT_PAD"
            | "NATIVE_STAMP_FOOTER_TEXT_PAD"
            | "STAMP_BORDER_STYLE"
            | "NATIVE_STAMP_BORDER_STYLE"
            | "STAMP_INNER_BORDER"
            | "STAMP_INNER_BORDER_STYLE"
            | "NATIVE_STAMP_INNER_BORDER_STYLE"
            | "NATIVE_STAMP_BACKGROUND"
            | "NATIVE_STAMP_IMAGE_POLICY"
            | "NATIVE_STAMP_IMAGE_ROTATE"
            | "NATIVE_STAMP_IMAGE_LABEL"
            | "NATIVE_STAMP_IMAGE_SIDE_LABEL"
            | "NATIVE_PAGES_BORDER_COLOUR"
            | "NATIVE_PAGES_BORDER_COLOR"
            | "NATIVE_PAGE_BORDER_COLOUR"
            | "NATIVE_PAGE_BORDER_COLOR"
            | "NATIVE_BORDER_COLOUR"
            | "NATIVE_BORDER_COLOR"
            | "NATIVE_DECORATIVE_BORDER_COLOUR"
            | "NATIVE_DECORATIVE_BORDER_COLOR" => (0, 12, &[], &[]),
            name if name.starts_with("COLOR_")
                || name.starts_with("COLOUR_")
                || name.starts_with("NATIVE_") =>
            {
                (0, 12, &[], &[])
            }
            _ => return Err(format!("Unsupported command {}", command.name)),
        };
    if !(min..=max).contains(&command.args.len()) {
        return Err(format!(
            "{} expects {min}..{max} arguments, received {}",
            command.name,
            command.args.len()
        ));
    }
    for &index in numbers.iter().filter(|&&i| i < command.args.len()) {
        let positive = matches!(
            command.name.as_str(),
            "ALBUM_PAGES_SIZE"
                | "NATIVE_PAGES_SIZE"
                | "NATIVE_PAGE_SIZE"
                | "STAMP_ADD_IMG"
                | "STAMP_ADD_BLANK"
                | "STAMP_ADD_BLANK_IMG"
        ) || (index == 1
            && matches!(
                command.name.as_str(),
                "ROW_START_FS"
                    | "PAGE_TEXT"
                    | "PAGE_TEXT_CENTRE"
                    | "PAGE_TEXT_RIGHT"
                    | "ALBUM_PAGES_TITLE"
                    | "ALBUM_PAGES_NUMBER"
                    | "ALBUM_PAGES_FOOTER_NUMBER"
                    | "ALBUM_PAGES_HEADER_NUMBER"
            ));
        let n = numeric(command, index, positive)?;
        if n < 0.0 && command.name != "STAMP_BOXES_SIZE_ADJUST" {
            return Err(format!(
                "{} argument {} must be nonnegative",
                command.name,
                index + 1
            ));
        }
    }
    for &index in strings.iter().filter(|&&i| i < command.args.len()) {
        if !command.args[index].quoted {
            return Err(format!(
                "{} argument {} must be quoted",
                command.name,
                index + 1
            ));
        }
    }
    for argument in &command.args {
        if argument.value.contains(['\0', '\r', '\n']) {
            return Err("Literal line breaks/control characters are not supported; use the AlbumEasy \\n escape".into());
        }
        if argument.quoted {
            let mut escaped = false;
            for c in argument.value.chars() {
                if c == '"' && !escaped {
                    return Err("Unescaped quote in argument".into());
                }
                escaped = c == '\\' && !escaped;
            }
            if escaped {
                return Err("Quoted argument ends with an incomplete escape".into());
            }
        } else if argument.value.is_empty()
            || argument
                .value
                .chars()
                .any(|c| c.is_whitespace() || "()#;\"".contains(c))
        {
            return Err("Invalid unquoted argument".into());
        }
    }
    if command.name == "ALBUM_STAMP_IMG_SETTING"
        && command.args.len() >= 3
        && !matches!(
            command.args[2].value.to_ascii_lowercase().as_str(),
            "true" | "false"
        )
    {
        return Err("Image stretch must be True or False".into());
    }
    if command.name == "ALBUM_PAGES_NUMBER" {
        if !matches!(
            command.args[2].value.to_ascii_uppercase().as_str(),
            "L" | "R" | "C" | "LR" | "RL" | "BL" | "BR" | "TL" | "TR" | "TC" // Added more alignments
        ) {
            return Err(format!(
                "Invalid page-number alignment: {}",
                command.args[2].value
            ));
        }
        if command.args.len() > 3 && command.args[3].value.parse::<u32>().is_err() {
            return Err("Page numbering start must be a nonnegative integer".into());
        }
    }
    if command.name == "STAMP_ADD_IMG"
        && command.args.len() == 7
        && command.args[6].value != "NO_FRAME"
    {
        // Allow it for now as a placeholder
    }
    Ok(())
}

fn is_page_start_command(name: &str) -> bool {
    matches!(
        name,
        "PAGE_START" | "NATIVE_PAGE_START" | "NATIVE_PAGE_BREAK"
    )
}

pub(super) fn validate_page(page: &LayoutPage) -> Result<()> {
    if page
        .commands
        .first()
        .is_none_or(|c| !is_page_start_command(&c.name))
    {
        return Err(format!("Page {} must begin with PAGE_START", page.index));
    }
    for (index, command) in page.commands.iter().enumerate() {
        validate(command).map_err(|e| format!("Line {}: {e}", command.source_line))?;
        match command.name.as_str() {
            name if is_page_start_command(name) && index != 0 => {
                return Err("Editing cannot add/remove page boundaries".into());
            }
            "ROW_START_ES"
            | "ROW_START_JS"
            | "ROW_START_FS"
            | "STAMP_ADD_IMG"
            | "STAMP_ADD"
            | "STAMP_ADD_BLANK"
            | "STAMP_ADD_BLANK_IMG"
            | "PAGE_TEXT"
            | "PAGE_TEXT_CENTRE"
            | "PAGE_TEXT_RIGHT"
            | "PAGE_VSPACE"
            | "PAGE_RULE_H"
            | "TEXT_LINE_LEADING"
            | "ROW_ALIGN_TOP"
            | "ROW_ALIGN_MIDDLE"
            | "ROW_ALIGN_BOTTOM"
            | "PAGE_START"
            | "PAGE_START_VAR"
            | "NATIVE_PAGE_START"
            | "NATIVE_PAGE_BREAK"
            | "NATIVE_PAGE_START_VAR"
            | "STAMP_HEADING"
            | "STAMP_HEADING_VA"
            | "STAMP_HEADING_PADDING"
            | "STAMP_FOOTER_TXT_ALIGN"
            | "STAMP_FOOTER_TXT_PAD"
            | "STAMP_BORDER_STYLE"
            | "STAMP_INNER_BORDER"
            | "STAMP_INNER_BORDER_STYLE"
            | "STAMP_BOXES_SIZE_ADJUST"
            | "ALBUM_PAGES_DECORATIVE_BORDER"
            | "ALBUM_PAGES_FOOTER_PAD" => {}
            name if name.starts_with("COLOR_STAMP_")
                || name.starts_with("COLOUR_STAMP_")
                || name.starts_with("ALBUM_STAMP_")
                || name.starts_with("NATIVE_STAMP_") => {}
            _ => {
                return Err(format!(
                    "{} is a document setting, not an editable page command",
                    command.name
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn validate_document(globals: &[LayoutCommand], pages: &[LayoutPage]) -> Result<()> {
    for command in globals {
        validate(command)?;
        if matches!(
            command.name.as_str(),
            "PAGE_START"
                | "NATIVE_PAGE_START"
                | "NATIVE_PAGE_BREAK"
                | "PAGE_TEXT"
                | "PAGE_TEXT_CENTRE"
                | "PAGE_TEXT_RIGHT"
                | "ROW_START_ES"
                | "ROW_START_JS"
                | "ROW_START_FS"
                | "STAMP_ADD_IMG"
                | "STAMP_ADD"
                | "STAMP_ADD_BLANK"
                | "STAMP_ADD_BLANK_IMG"
        ) {
            return Err(format!("{} cannot precede the first page", command.name));
        }
    }
    let required_groups: &[(&str, &[&str])] = &[
        (
            "ALBUM_PAGES_SIZE",
            &["ALBUM_PAGES_SIZE", "NATIVE_PAGES_SIZE", "NATIVE_PAGE_SIZE"],
        ),
        (
            "ALBUM_PAGES_MARGINS",
            &[
                "ALBUM_PAGES_MARGINS",
                "ALBUM_PAGES_MARGINSE",
                "NATIVE_PAGES_MARGINS",
                "NATIVE_PAGE_MARGINS",
                "NATIVE_PAGES_MARGINSE",
                "NATIVE_PAGE_MARGINSE",
            ],
        ),
        (
            "ALBUM_PAGES_SPACING",
            &[
                "ALBUM_PAGES_SPACING",
                "NATIVE_PAGES_SPACING",
                "NATIVE_PAGE_SPACING",
            ],
        ),
    ];
    for &(label, aliases) in required_groups {
        if !globals.iter().any(|c| aliases.contains(&c.name.as_str())) {
            return Err(format!("Missing required command {label}"));
        }
    }
    if pages.is_empty() {
        return Err("At least one PAGE_START is required".into());
    }
    for (index, page) in pages.iter().enumerate() {
        if page.index != index + 1 {
            return Err("Page indexes must be contiguous and one-based; zero is reserved for global settings".into());
        }
        validate_page(page)?;
    }
    Ok(())
}

pub(super) fn parse(text: &str) -> (Vec<LayoutCommand>, Vec<LayoutPage>, Vec<String>) {
    let mut globals = Vec::new();
    let mut pages: Vec<LayoutPage> = Vec::new();
    let mut errors = Vec::new();
    let mut lexer = Lexer {
        chars: text.trim_start_matches('\u{feff}').chars().collect(),
        offset: 0,
        line: 1,
    };
    while lexer.skip() {
        let line = lexer.line;
        match lexer.command() {
            Ok(mut command) => {
                command.source_line = line;
                if let Err(error) = validate(&command) {
                    errors.push(format!("Line {line}: {error}"));
                }
                if is_page_start_command(&command.name) {
                    pages.push(LayoutPage {
                        index: pages.len() + 1,
                        commands: vec![command],
                    });
                } else if let Some(page) = pages.last_mut() {
                    page.commands.push(command);
                } else {
                    globals.push(command);
                }
            }
            Err(error) => {
                errors.push(format!("Line {line}: {error}"));
                while lexer.peek().is_some_and(|c| c != '\n') {
                    lexer.bump();
                }
            }
        }
    }
    if errors.is_empty()
        && let Err(error) = validate_document(&globals, &pages)
    {
        errors.push(error);
    }
    (globals, pages, errors)
}

struct Lexer {
    chars: Vec<char>,
    offset: usize,
    line: usize,
}

impl Lexer {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.offset).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.offset += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }
    fn skip(&mut self) -> bool {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == ';' => {
                    self.bump();
                }
                Some('#') => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                }
                _ => return self.peek().is_some(),
            }
        }
    }
    fn command(&mut self) -> Result<LayoutCommand> {
        let mut name = String::new();
        while self
            .peek()
            .is_some_and(|c| c.is_alphabetic() || c.is_ascii_digit() || c == '_')
        // Allow all casing
        {
            name.push(self.bump().ok_or("Unexpected EOF")?);
        }
        let name = name.to_ascii_uppercase(); // Normalize to uppercase internally
        if name.is_empty() {
            return Err("Expected an AlbumEasy command".into());
        }
        while self
            .peek()
            .is_some_and(|c| c == ' ' || c == '\t' || c == '\r')
        {
            self.bump();
        }
        let mut args = Vec::new();
        if name == "STAMPALBUM" && self.peek().is_some_and(|c| c.is_ascii_digit()) {
            let mut version = String::new();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                version.push(self.bump().ok_or("Unexpected EOF")?);
            }
            args.push(Argument {
                value: version,
                quoted: false,
            });
        } else if self.peek() == Some('(') {
            self.bump();
            loop {
                while self.peek().is_some_and(char::is_whitespace) {
                    self.bump();
                }
                match self.peek() {
                    Some(')') => {
                        self.bump();
                        break;
                    }
                    None => return Err(format!("Unterminated argument list for {name}")),
                    Some('"') => {
                        self.bump();
                        let mut value = String::new();
                        let mut escaped = false;
                        loop {
                            match self.bump() {
                                Some('"') if !escaped => break,
                                Some(c) => {
                                    value.push(c);
                                    escaped = c == '\\' && !escaped;
                                }
                                None => {
                                    return Err(format!("Unterminated quoted argument for {name}"));
                                }
                            }
                        }
                        args.push(Argument {
                            value,
                            quoted: true,
                        });
                        if self.peek().is_some_and(|c| !c.is_whitespace() && c != ')') {
                            return Err("Arguments must be separated by whitespace".into());
                        }
                    }
                    Some('#' | '(') => return Err("Unexpected character inside arguments".into()),
                    Some(_) => {
                        let mut value = String::new();
                        while self.peek().is_some_and(|c| !c.is_whitespace() && c != ')') {
                            value.push(self.bump().ok_or("Unexpected EOF")?);
                        }
                        args.push(Argument {
                            value,
                            quoted: false,
                        });
                    }
                }
            }
        }
        if self
            .peek()
            .is_some_and(|c| !c.is_whitespace() && c != ';' && c != '#' && c != ')')
        {
            return Err(format!("Unexpected trailing input after {name}"));
        }
        Ok(LayoutCommand {
            name,
            args,
            source_line: 0,
        })
    }
}

pub(super) fn serialize(globals: &[LayoutCommand], pages: &[LayoutPage]) -> Result<String> {
    validate_document(globals, pages)?;
    let mut output = String::new();
    for command in globals.iter().chain(pages.iter().flat_map(|p| &p.commands)) {
        if command.name == "STAMPALBUM" && command.args.len() == 1 {
            output.push_str("STAMPALBUM ");
            output.push_str(&command.args[0].value);
            output.push('\n');
            continue;
        }
        output.push_str(&command.name);
        if !command.args.is_empty() {
            output.push_str(" (");
            for (index, argument) in command.args.iter().enumerate() {
                if index != 0 {
                    output.push(' ');
                }
                if argument.quoted {
                    output.push('"');
                }
                output.push_str(&argument.value);
                if argument.quoted {
                    output.push('"');
                }
            }
            output.push(')');
        }
        output.push('\n');
    }
    Ok(output)
}
