//! `-h`/`--help` and `--version` on every subcommand (#236): `tswift build --help` prints the
//! usage of `build` and exits with status 0.

use std::ffi::OsString;
use std::path::Path;

const CRATES: &str = "\
    --deps <Cargo.toml or dir>   build the [dependencies] of a Cargo package and make each one
                                 importable
    --extern <name>=<path>       a crate built by the same rustc as tswiftc (`.rlib`, `.rmeta`)
    -L <dir>                     where rustc looks for crates
";

/// What a subcommand's arguments ask for before any real work.
#[derive(Debug, PartialEq, Eq)]
pub enum Meta {
    Help,
    Version,
}

/// `-h`/`--help` or `-V`/`--version` among `args`, before `--` and, for `run`, before the program
/// (whose own arguments follow it: `tswift run app.tswift --help` passes `--help` to the program).
pub fn meta_flag(cmd: &str, args: &[OsString]) -> Option<Meta> {
    for a in args {
        let s = a.to_str();
        match s {
            Some("--") => return None,
            Some("-h" | "--help") => return Some(Meta::Help),
            Some("-V" | "--version") => return Some(Meta::Version),
            _ if cmd == "run" && is_program(a) => return None,
            _ => {}
        }
    }
    None
}

fn is_program(a: &OsString) -> bool {
    let p = Path::new(a);
    p.extension().is_some_and(|e| e == "tswift") || p.is_dir()
}

/// The help text of subcommand `cmd`.
pub fn text(cmd: &str) -> String {
    match cmd {
        "run" => format!(
            "\
tswift run: compile (cached) and run a program

USAGE:
    tswift run [--release] [crates] <file.tswift | dir> [args...]
    tswift run [--release] [--package-path <dir>] [args...]      in a package

Everything after the program is passed to it. Several files, or a directory, are compiled together
as one module. In a package (tswift.toml here or above, or --package-path), the package is built
and its program run.

OPTIONS:
    --release, -O                optimized build
    --package-path <dir>         the package directory
{CRATES}    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "build" => format!(
            "\
tswift build: compile a program to an executable

USAGE:
    tswift build [--release] [crates] [-o <out>] <file.tswift | dir>... [-- <rustc flags>...]
    tswift build [--release] [--package-path <dir>]                    in a package

OPTIONS:
    --release, -O                optimized build
    -o <out>                     the executable to write (default: the program's name)
    --package-path <dir>         the package directory
{CRATES}    -- <rustc flags>...          passed to rustc as they are
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "test" => format!(
            "\
tswift test: compile and run test programs

USAGE:
    tswift test [--release] [crates] [<file-or-dir>...]     (default: ./tests)
    tswift test [--release] [--package-path <dir>]          in a package

A test passes when it exits with status 0 and, if a `<name>.out` file sits next to it, its stdout
equals that file.

OPTIONS:
    --release, -O                optimized build
    --package-path <dir>         the package directory
{CRATES}    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "setup" => "\
tswift setup: install the pinned toolchain and the compiler

USAGE:
    tswift setup [--bundle <path-or-url>] [--force]

OPTIONS:
    --bundle <path-or-url>       install from this release bundle instead of downloading it
    --force                      download and install again even if this version is installed
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        .to_string(),
        "lsp" => "\
tswift lsp: a Language Server Protocol server, for editors

USAGE:
    tswift lsp

Speaks the Language Server Protocol over stdin and stdout; an editor starts it. It gives the
outline (document symbols) of a file, the compiler's errors and warnings when a file is opened
or saved (a check without code generation, of the file's module or package), go to definition
and hover (with the types the compiler inferred, after a check without errors).

OPTIONS:
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain

ENVIRONMENT:
    TSWIFT_LSP_LOG=1             log every message to stderr
    TSWIFTC, TSWIFT_CACHE_DIR    as for `tswift build` (checks use <cache>/lsp, and clean it)
"
        .to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(xs: &[&str]) -> Vec<OsString> {
        xs.iter().map(OsString::from).collect()
    }

    #[test]
    fn finds_help_and_version_flags() {
        assert_eq!(meta_flag("build", &args(&["--release", "--help"])), Some(Meta::Help));
        assert_eq!(meta_flag("test", &args(&["-h"])), Some(Meta::Help));
        assert_eq!(meta_flag("setup", &args(&["--version"])), Some(Meta::Version));
        assert_eq!(meta_flag("build", &args(&["a.tswift", "--", "--help"])), None);
        // a program's own arguments
        assert_eq!(meta_flag("run", &args(&["app.tswift", "--help"])), None);
        assert_eq!(meta_flag("run", &args(&["--release", "-h", "app.tswift"])), Some(Meta::Help));
    }

    #[test]
    fn every_command_has_help() {
        for c in ["run", "build", "test", "setup", "lsp"] {
            let t = text(c);
            assert!(t.starts_with(&format!("tswift {c}: ")), "{c}");
            assert!(t.contains("-h, --help"), "{c}");
        }
    }
}
