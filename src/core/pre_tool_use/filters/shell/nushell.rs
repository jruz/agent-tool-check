use brush_parser::ast;
use nu_parser::TokenContents;
use nu_protocol::Span;

use super::{Context, Error, check_source, literal_word, static_word};

pub fn check(context: &Context, arguments: &[&ast::Word]) -> Result<(), Error> {
    let mut args = arguments.iter();
    while let Some(word) = args.next() {
        let flag = static_word(word)?;
        let Some(flag) = flag else { continue };
        if let Some(script) = flag.strip_prefix("--commands=") {
            return inspect(context, script, 0);
        }
        if flag == "--commands"
            || (flag.starts_with('-') && !flag.starts_with("--") && flag.ends_with('c'))
        {
            let arg = args.next().ok_or_else(invalid)?;
            let script = literal_word(arg)?;
            return inspect(context, &script, 0);
        }
        if flag == "--" {
            break;
        }
    }
    Ok(())
}

fn invalid() -> Error {
    let reason = "Could not inspect this Nushell command".to_owned();
    Error::Policy(reason)
}

fn inspect(context: &Context, script: &str, depth: usize) -> Result<(), Error> {
    if depth > 64 {
        let reason = invalid();
        return Err(reason);
    }
    let bytes = script.as_bytes();
    let (tokens, error) = nu_parser::lex(bytes, 0, &[], &[], true);
    if error.is_some() {
        let reason = invalid();
        return Err(reason);
    }
    let mut words = Vec::new();
    for token in tokens {
        if token.contents != TokenContents::Item {
            visit(context, &words)?;
            words.clear();
            continue;
        }
        let span = token.span;
        let raw = script.get(span.start..span.end).ok_or_else(invalid)?;
        if let Some(group) = block(raw) {
            inspect(context, group, depth + 1)?;
        }
        let first = words.is_empty();
        let value = argument(raw, span, first)?;
        words.push(value);
    }
    visit(context, &words)
}

fn block(raw: &str) -> Option<&str> {
    if let Some(body) = raw.strip_prefix('{') {
        return body.strip_suffix('}');
    }
    let body = raw.strip_prefix('(')?;
    body.strip_suffix(')')
}

fn argument(raw: &str, span: Span, first: bool) -> Result<String, Error> {
    let value = if first {
        raw.trim_start_matches('^')
    } else {
        raw
    };
    let bytes = value.as_bytes();
    let (literal, error) = nu_parser::unescape_unquote_string(bytes, span);
    if error.is_some() {
        let reason = invalid();
        return Err(reason);
    }
    let escaped = literal.replace('\'', "'\\''");
    Ok(format!("'{escaped}'"))
}

fn visit(context: &Context, words: &[String]) -> Result<(), Error> {
    if words.is_empty() {
        Ok(())
    } else {
        let command = words.join(" ");
        check_source(context, &command)
    }
}
