use anyhow::{Result, bail};

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub paths: Vec<String>,
    pub derivation: bool,
    pub impure: bool,
    pub dot: bool,
    pub diff: bool,
    pub store: Option<String>,
    pub help: bool,
    pub version: bool,
    pub nix_options: Vec<(String, String)>,
    pub file: Option<String>,
}

const LONG_OPTIONS: &[&str] = &[
    "--help",
    "--version",
    "--derivation",
    "--impure",
    "--dot",
    "--diff",
    "--store",
    "--option",
    "--file",
];

pub fn parse_args() -> Result<Config> {
    parse(std::env::args().skip(1))
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Config> {
    let mut args = args.into_iter();
    let mut config = Config::default();

    while let Some(arg) = args.next() {
        // `--name=value` is split so both spellings share one code path.
        let (flag, mut inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (arg.as_str(), None),
        };
        let mut value = |args: &mut dyn Iterator<Item = String>| match inline.take() {
            Some(v) => Ok(v),
            None => args
                .next()
                .ok_or_else(|| anyhow::anyhow!("option '{flag}' requires an argument")),
        };

        match flag {
            "-h" | "--help" => config.help = true,
            "-V" | "-v" | "--version" => config.version = true,
            "-d" | "--derivation" => config.derivation = true,
            "--impure" => config.impure = true,
            "--dot" => config.dot = true,
            "--diff" => config.diff = true,
            "--store" => config.store = Some(value(&mut args)?),
            "-f" | "--file" => config.file = Some(value(&mut args)?),
            "--option" => {
                let name = value(&mut args)?;
                let Some(val) = args.next() else {
                    bail!("option '--option' requires two arguments: NAME VALUE");
                };
                config.nix_options.push((name, val));
            }
            "--" => {
                config.paths.extend(args);
                break;
            }
            _ if flag.starts_with('-') && flag.len() > 1 => match closest_option(flag) {
                Some(hint) => bail!("unknown option '{flag}', did you mean '{hint}'?"),
                None => bail!("unknown option '{flag}'"),
            },
            _ => {
                config.paths.push(arg);
                continue;
            }
        }
        if inline.is_some() {
            bail!("option '{flag}' does not take an argument");
        }
    }

    if config.help || config.version {
        return Ok(config);
    }
    if config.dot && config.diff {
        bail!("'--dot' and '--diff' cannot be used together");
    }
    if config.diff && config.paths.len() != 2 {
        bail!(
            "'--diff' requires exactly two installables, got {}",
            config.paths.len()
        );
    }

    Ok(config)
}

fn closest_option(unknown: &str) -> Option<&'static str> {
    if !unknown.starts_with("--") {
        return None;
    }
    LONG_OPTIONS
        .iter()
        .map(|opt| (edit_distance(unknown, opt), *opt))
        .filter(|(d, _)| *d <= 2)
        .min()
        .map(|(_, opt)| opt)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b = b.as_bytes();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.bytes().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(ca != *cb);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[b.len()]
}

pub fn print_help() {
    print!(
        r#"Interactively browse dependency graphs of Nix derivations

Usage: nix-tree [OPTIONS] [INSTALLABLE]...

Arguments:
  [INSTALLABLE]...  Store paths, symlinks to them, or flake references.
                    Defaults to the system and user profiles.

Options:
  -d, --derivation           Show build-time dependencies (works on unbuilt
                             derivations)
  -f, --file <FILE>          Interpret installables as attribute paths in FILE
      --impure               Allow access to mutable paths and repositories
      --store <URL>          Nix store to query, e.g. "daemon" or
                             "https://cache.nixos.org" (see "nix help-stores")
      --option <NAME> <VALUE>
                             Pass a setting on to nix (repeatable)
      --dot                  Print the graph in Graphviz dot format and exit
      --diff                 Compare the closures of two installables and exit
  -h, --help                 Print help
  -V, --version              Print version

Examples:
  nix-tree                                   Browse the current system
  nix-tree nixpkgs#hello                     Runtime closure of a flake output
  nix-tree -d nixpkgs#hello                  Build-time closure, without building
  nix-tree --dot ./result | dot -Tsvg > deps.svg
  nix-tree --diff /nix/var/nix/profiles/system-{{41,42}}-link

Press ? inside the TUI for keybindings.
"#
    );
}

pub fn print_version() {
    println!("nix-tree {}", env!("CARGO_PKG_VERSION"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(args: &[&str]) -> Config {
        parse(args.iter().map(|s| s.to_string())).unwrap()
    }

    fn parse_err(args: &[&str]) -> String {
        parse(args.iter().map(|s| s.to_string()))
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn values_separate_or_inline() {
        for args in [
            &["--store", "daemon", "--file", "x.nix"][..],
            &["--store=daemon", "--file=x.nix"],
            &["--store=daemon", "-f", "x.nix"],
        ] {
            let c = parse_ok(args);
            assert_eq!(c.store.as_deref(), Some("daemon"));
            assert_eq!(c.file.as_deref(), Some("x.nix"));
        }
    }

    #[test]
    fn nix_options_accumulate() {
        let c = parse_ok(&["--option", "a", "1", "--option", "b", "2"]);
        assert_eq!(
            c.nix_options,
            [("a".into(), "1".into()), ("b".into(), "2".into())]
        );
    }

    #[test]
    fn double_dash_ends_options() {
        let c = parse_ok(&["-d", "--", "--dot", "-x"]);
        assert!(c.derivation && !c.dot);
        assert_eq!(c.paths, ["--dot", "-x"]);
    }

    #[test]
    fn installables_may_contain_equals() {
        assert_eq!(parse_ok(&["./a=b"]).paths, ["./a=b"]);
    }

    #[test]
    fn missing_and_unexpected_values() {
        assert!(parse_err(&["--store"]).contains("requires an argument"));
        assert!(parse_err(&["--option", "a"]).contains("two arguments"));
        assert!(parse_err(&["--dot=yes"]).contains("does not take an argument"));
    }

    #[test]
    fn unknown_options() {
        assert!(parse_err(&["--stroe"]).contains("did you mean '--store'"));
        assert_eq!(
            parse_err(&["--frobnicate"]),
            "unknown option '--frobnicate'"
        );
        assert_eq!(parse_err(&["-x"]), "unknown option '-x'");
    }

    #[test]
    fn help_wins_over_validation() {
        assert!(parse_ok(&["--diff", "--help"]).help);
    }
}
