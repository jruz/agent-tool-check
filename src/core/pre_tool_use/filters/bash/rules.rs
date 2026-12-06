use brush_parser::ast;

use super::super::shell;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Blocked(&'static str),
    #[error(transparent)]
    DurationPattern(#[from] regex::Error),
    #[error(transparent)]
    Shell(#[from] shell::Error),
}

pub fn check_standalone_sleep(program: &ast::Program) -> Result<(), Error> {
    let words = standalone_words(program);
    if let Some((executable, duration)) = words
        && is_sleep(executable, duration)?
    {
        let error = Error::Blocked(
            "`sleep <duration>` is blocked. Your background job will notify you when it\u{2019}s done.",
        );
        return Err(error);
    }
    Ok(())
}

fn is_sleep(executable: &ast::Word, duration: &ast::Word) -> Result<bool, Error> {
    let executable = shell::static_word(executable)?;
    if executable.as_deref() == Some("sleep")
        && let Some(duration) = shell::static_word(duration)?
    {
        let pattern = regex::Regex::new(r"\A(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)[smhd]?\z")?;
        let matches = pattern.is_match(&duration);
        return Ok(matches);
    }
    Ok(false)
}

fn standalone_words(program: &ast::Program) -> Option<(&ast::Word, &ast::Word)> {
    let [commands] = program.complete_commands.as_slice() else {
        return None;
    };
    let [item] = commands.0.as_slice() else {
        return None;
    };
    let pipeline = &item.0.first;
    if !item.0.additional.is_empty()
        || pipeline.timed.is_some()
        || pipeline.bang
        || matches!(item.1, ast::SeparatorOperator::Async)
    {
        return None;
    }
    let [ast::Command::Simple(command)] = pipeline.seq.as_slice() else {
        return None;
    };
    let (None, Some(executable), Some(suffix)) =
        (&command.prefix, &command.word_or_name, &command.suffix)
    else {
        return None;
    };
    match suffix.0.as_slice() {
        [ast::CommandPrefixOrSuffixItem::Word(argument)] => Some((executable, argument)),
        _ => None,
    }
}

pub fn run(
    executable: &str,
    arguments: &[Option<String>],
    execution: shell::Execution,
) -> Result<(), Error> {
    let first = argument(arguments, 0);
    let second = argument(arguments, 1);
    let reason = match executable {
        "cargo" if first == Some("install") && has_argument(arguments, "--path") => {
            Some("Use `just install` instead")
        }
        "npm" if first == Some("run") => Some("Use `just <task>` instead of `npm run`"),
        "npx" if first == Some("playwright") && second == Some("install") => {
            Some("Use `just playwright-install` instead")
        }
        "npx" if first == Some("run") => Some("Use `just <task>` instead of `npx run`"),
        "age" if has_argument(arguments, "--decrypt") => {
            Some("Access to sensitive command blocked")
        }
        "sops"
            if ["decrypt", "exec-env", "exec-file", "--decrypt", "-d"]
                .iter()
                .any(|argument| has_argument(arguments, argument)) =>
        {
            Some(
                "Direct SOPS decryption is blocked. Read the encrypted YAML directly to inspect keys and unencrypted values. Use `just sops-decrypt-dev` to generate `.env` and `just dotenv-show` for masked inspection, where these recipes exist.",
            )
        }
        "gleam" if first == Some("run") => Some("Use just run instead"),
        "security" => Some("Access to macOS security command blocked"),
        "history" | "fc" => Some("Access to shell history blocked"),
        "atuin" if matches!(first, Some("search" | "history" | "stats" | "key")) => {
            Some("Access to shell history blocked")
        }
        "git" => git_reason(arguments),
        "env" if execution == shell::Execution::Container => {
            Some("Never read container environment variables")
        }
        "env"
            if arguments
                .iter()
                .flatten()
                .any(|argument| argument.starts_with("SKIP_HOOKS=")) =>
        {
            Some("Don't skip hooks")
        }
        _ => snapshot_reason(executable, arguments),
    };
    match reason {
        Some(reason) => {
            let error = Error::Blocked(reason);
            Err(error)
        }
        None => Ok(()),
    }
}

fn git_reason(arguments: &[Option<String>]) -> Option<&'static str> {
    let (subcommand, options) = arguments.split_first()?;
    let subcommand = subcommand.as_deref()?;
    if skips_git_hooks(subcommand, options) {
        return Some("Don't skip hooks");
    }
    match subcommand {
        "merge" if !allows_git_merge(options) => {
            Some("Use `git merge --ff-only` or `git merge --abort`.")
        }
        "pull"
            if has_argument(options, "--no-rebase") || has_argument(options, "--rebase=false") =>
        {
            Some("Don't disable rebasing with `git pull`. Use `git pull --rebase` instead.")
        }
        "filter-branch" if has_argument(options, "--all") => Some(
            "Never use --all with git filter-branch \u{2014} it overwrites backup branches. Target specific branches instead.",
        ),
        _ => None,
    }
}

fn allows_git_merge(arguments: &[Option<String>]) -> bool {
    if matches!(arguments, [Some(option)] if option == "--abort") {
        return true;
    }
    let mut fast_forward_only = false;
    for argument in arguments {
        match argument.as_deref() {
            Some("--") => break,
            Some("--ff-only") => fast_forward_only = true,
            Some(
                "-q"
                | "--quiet"
                | "-v"
                | "--verbose"
                | "-n"
                | "--stat"
                | "--no-stat"
                | "--verify-signatures"
                | "--verify",
            ) => {}
            Some(operand) if !operand.starts_with('-') => {}
            Some(_) | None => return false,
        }
    }
    fast_forward_only
}

fn skips_git_hooks(subcommand: &str, arguments: &[Option<String>]) -> bool {
    let mut arguments = arguments.iter().map(Option::as_deref);
    while let Some(argument) = arguments.next() {
        let Some(argument) = argument else {
            continue;
        };
        if argument == "--" {
            break;
        }
        let option = match argument.split_once('=') {
            Some((name, _)) => name,
            None => argument,
        };
        if option.starts_with("--no-v") && "--no-verify".starts_with(option) {
            return true;
        }
        if subcommand != "commit" {
            continue;
        }
        if matches!(
            argument,
            "--message"
                | "--file"
                | "--reuse-message"
                | "--reedit-message"
                | "--fixup"
                | "--squash"
                | "--author"
                | "--date"
                | "--template"
                | "--cleanup"
                | "--trailer"
        ) {
            arguments.next();
            continue;
        }
        if let Some(short) = argument
            .strip_prefix('-')
            .filter(|short| !short.starts_with('-'))
        {
            let mut flags = short.chars().peekable();
            while let Some(flag) = flags.next() {
                if flag == 'n' {
                    return true;
                }
                if matches!(flag, 'm' | 'F' | 'C' | 'c' | 't' | 'S' | 'u' | 'U') {
                    if matches!(flag, 'm' | 'F' | 'C' | 'c' | 't') && flags.peek().is_none() {
                        arguments.next();
                    }
                    break;
                }
            }
        }
    }
    false
}

fn snapshot_reason(executable: &str, arguments: &[Option<String>]) -> Option<&'static str> {
    let test_launcher = matches!(
        executable,
        "bun"
            | "cargo"
            | "just"
            | "npm"
            | "npx"
            | "playwright"
            | "pnpm"
            | "pytest"
            | "python"
            | "python3"
            | "uv"
    );
    let updates_snapshots = test_launcher
        && (has_argument(arguments, "--update-snapshots")
            || has_argument(arguments, "--update_snapshots"));
    updates_snapshots.then_some("Only run update-snapshots after investigating the test results and confirming the diff is not a bug. Ask the user to run this command manually.")
}

pub fn check_bindings(executable: &str, arguments: &[&ast::Word]) -> Result<(), Error> {
    let binds_variables = matches!(
        executable,
        "declare" | "env" | "export" | "local" | "readonly" | "typeset"
    );
    let skips_hooks = binds_variables
        && arguments.iter().any(|word| {
            let value = brush_parser::unquote_str(&word.value);
            value == "SKIP_HOOKS" || value.starts_with("SKIP_HOOKS=")
        });
    if skips_hooks {
        let error = Error::Blocked("Don't skip hooks");
        Err(error)
    } else {
        Ok(())
    }
}

pub fn check_assignment(assignment: &ast::Assignment) -> Result<(), Error> {
    let name = match &assignment.name {
        ast::AssignmentName::VariableName(name)
        | ast::AssignmentName::ArrayElementName(name, _) => name,
    };
    if name == "SKIP_HOOKS" {
        let error = Error::Blocked("Don't skip hooks");
        Err(error)
    } else {
        Ok(())
    }
}

fn argument(arguments: &[Option<String>], index: usize) -> Option<&str> {
    arguments.get(index).and_then(Option::as_deref)
}

fn has_argument(arguments: &[Option<String>], expected: &str) -> bool {
    arguments
        .iter()
        .flatten()
        .any(|argument| argument == expected)
}
