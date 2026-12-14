//! Shared line lexer, argument parsers, and save/restore helpers for
//! `.stampalbum` and AlbumEasy command streams.

use super::Result;

/// A single parsed command argument, preserving whether it was double-quoted.
#[derive(Debug)]
pub(super) struct Argument {
    pub value: String,
    pub quoted: bool,
}

/// Strips trailing `#` comments outside double quotes and parenthesized argument lists.
pub(super) fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    let mut parens = 0usize;
    for (index, character) in line.char_indices() {
        if character == '"' && !escaped {
            quoted = !quoted;
        }
        if !quoted {
            if character == '(' {
                parens += 1;
            } else if character == ')' {
                parens = parens.saturating_sub(1);
            }
        }
        if character == '#' && !quoted && parens == 0 {
            return &line[..index];
        }
        escaped = character == '\\' && !escaped;
        if character != '\\' {
            escaped = false;
        }
    }
    line
}

/// Parses a single `COMMAND_NAME (arg1 "arg2" ...)` line into an uppercase command name
/// and its tokenized arguments.
pub(super) fn parse_command(line: &str) -> Result<(String, Vec<Argument>)> {
    let open = line
        .find('(')
        .ok_or("Expected a command followed by parenthesized arguments")?;
    let name = line[..open].trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || byte == b'_')
    {
        return Err("Command names must contain ASCII letters and underscores".into());
    }
    let remainder = line[open + 1..].trim();
    let body = remainder
        .strip_suffix(')')
        .ok_or("Command arguments must end with `)`")?;
    let name = name.to_ascii_uppercase();
    parse_arguments(&name, body).map(|args| (name, args))
}

fn parse_arguments(name: &str, body: &str) -> Result<Vec<Argument>> {
    let mut arguments = Vec::new();
    let mut chars = body.chars().peekable();
    while let Some(character) = chars.peek().copied() {
        if character.is_whitespace() {
            chars.next();
            continue;
        }
        if character == '"' {
            chars.next();
            let mut value = String::new();
            let mut closed = false;
            while let Some(character) = chars.next() {
                match character {
                    '"' => {
                        closed = true;
                        break;
                    }
                    '\\' => match chars.next() {
                        Some('"') => value.push('"'),
                        Some('\\') => value.push('\\'),
                        Some('n') => value.push('\n'),
                        Some(other) => {
                            return Err(format!(
                                "{name} contains unsupported string escape `\\{other}`"
                            ));
                        }
                        None => return Err(format!("{name} has an incomplete string escape")),
                    },
                    other => value.push(other),
                }
            }
            if !closed {
                return Err(format!("{name} has an unterminated quoted argument"));
            }
            if chars.peek().is_some_and(|next| !next.is_whitespace()) {
                return Err(format!("{name} arguments must be separated by whitespace"));
            }
            arguments.push(Argument {
                value,
                quoted: true,
            });
        } else {
            let mut value = String::new();
            while let Some(character) = chars.peek().copied() {
                if character.is_whitespace() {
                    break;
                }
                if matches!(character, '(' | ')' | '"') {
                    return Err(format!("{name} has an invalid unquoted argument"));
                }
                value.push(character);
                chars.next();
            }
            arguments.push(Argument {
                value,
                quoted: false,
            });
        }
    }
    Ok(arguments)
}

pub(super) fn numbers(name: &str, arguments: &[Argument], count: usize) -> Result<Vec<f64>> {
    if arguments.len() != count {
        return Err(format!(
            "{name} requires exactly {count} numeric arguments, received {}",
            arguments.len()
        ));
    }
    arguments
        .iter()
        .enumerate()
        .map(|(index, argument)| number(argument, name, index + 1))
        .collect()
}

pub(super) fn save_stamp_settings<T>(saved: &mut Option<T>, settings: T, name: &str) -> Result<()> {
    if saved.is_some() {
        return Err(format!(
            "{name}: stamp settings have already been saved; restore before saving again"
        ));
    }
    *saved = Some(settings);
    Ok(())
}

pub(super) fn restore_stamp_settings<T>(saved: &mut Option<T>, name: &str) -> Result<T> {
    saved
        .take()
        .ok_or_else(|| format!("{name}: stamp settings have not been saved; save before restoring"))
}

pub(super) fn integer(argument: &Argument, name: &str, index: usize) -> Result<i32> {
    if argument.quoted {
        return Err(format!(
            "{name} argument {index} must be an unquoted integer"
        ));
    }
    argument
        .value
        .parse::<i32>()
        .map_err(|_| format!("{name} argument {index} must be a signed 32-bit integer"))
}

pub(super) fn number(argument: &Argument, name: &str, index: usize) -> Result<f64> {
    if argument.quoted {
        return Err(format!(
            "{name} argument {index} must be numeric, not quoted"
        ));
    }
    let value = argument
        .value
        .parse::<f64>()
        .map_err(|_| format!("{name} argument {index} must be a finite numeric value"))?;
    if !value.is_finite() {
        return Err(format!("{name} argument {index} must be finite"));
    }
    Ok(value)
}

pub(super) fn boolean(argument: &Argument, name: &str, index: usize) -> Result<bool> {
    if argument.quoted {
        return Err(format!("{name} argument {index} must be true or false"));
    }
    match argument.value.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("{name} argument {index} must be true or false")),
    }
}

pub(super) fn words(name: &str, arguments: &[Argument], count: usize) -> Result<Vec<String>> {
    if arguments.len() != count {
        return Err(format!(
            "{name} requires exactly {count} text arguments, received {}",
            arguments.len()
        ));
    }
    arguments
        .iter()
        .map(|argument| unquoted(argument, name))
        .collect()
}

pub(super) fn unquoted(argument: &Argument, name: &str) -> Result<String> {
    if argument.value.is_empty() {
        return Err(format!("{name} text arguments must not be empty"));
    }
    Ok(argument.value.clone())
}

pub(super) fn quoted(argument: &Argument, name: &str) -> Result<String> {
    if !argument.quoted || argument.value.is_empty() {
        return Err(format!(
            "{name} image path must be a non-empty quoted string"
        ));
    }
    Ok(argument.value.clone())
}

pub(super) fn quoted_text(argument: &Argument, name: &str) -> Result<String> {
    if !argument.quoted {
        return Err(format!("{name} caption text must be quoted"));
    }
    Ok(argument.value.clone())
}

pub(super) fn set_once<T>(slot: &mut Option<T>, value: T, command: &str) -> Result<()> {
    if slot.is_some() {
        return Err(format!("Duplicate {command} command"));
    }
    *slot = Some(value);
    Ok(())
}
