//! `-h`/`--help` and `--version` on every subcommand (#236): `rustyswift build --help` prints the
//! usage of `build` and exits with status 0.

use std::ffi::OsString;
use std::path::Path;

const CRATES: &str = "\
    --deps <Cargo.toml or dir>   build the [dependencies] of a Cargo package and make each one
                                 importable
    --extern <name>=<path>       a crate built by the same rustc as rustyswiftc (`.rlib`, `.rmeta`)
    -L <dir>                     where rustc looks for crates
    -D <name>                    set a custom condition: `#if NAME` is true (a debug build,
                                 without --release, also sets `DEBUG`)
";

/// What a subcommand's arguments ask for before any real work.
#[derive(Debug, PartialEq, Eq)]
pub enum Meta {
    Help,
    Version,
}

/// `-h`/`--help` or `-V`/`--version` among `args`, before `--` and, for `run`, before the program
/// (whose own arguments follow it: `rustyswift run app.swift --help` passes `--help` to the program).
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
    p.extension().is_some_and(|e| e == "swift") || p.is_dir()
}

/// The help text of subcommand `cmd`.
pub fn text(cmd: &str) -> String {
    match cmd {
        "run" => format!(
            "\
rustyswift run: compile (cached) and run a program

USAGE:
    rustyswift run [--release] [crates] <file.swift | dir> [args...]
    rustyswift run [--release] [--package-path <dir>] [args...]      in a package

Everything after the program is passed to it. Several files, or a directory, are compiled together
as one module. In a package (rustyswift.toml here or above, or --package-path), the package is built
and its program run.

OPTIONS:
    --release, -O                optimized build
    --threads <N | auto>         run tasks on the threaded executor with N workers (auto: one per
                                 CPU); a package's `[async] threads` sets it too
    --package-path <dir>         the package directory
{CRATES}    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "build" => format!(
            "\
rustyswift build: compile a program to an executable

USAGE:
    rustyswift build [--release] [crates] [-o <out>] <file.swift | dir>... [-- <rustc flags>...]
    rustyswift build [--release] [--package-path <dir>]                    in a package

OPTIONS:
    --release, -O                optimized build
    --threads <N | auto>         run tasks on the threaded executor with N workers (auto: one per
                                 CPU); a package's `[async] threads` sets it too
    -o <out>                     the executable to write (default: the program's name)
    --package-path <dir>         the package directory
{CRATES}    -- <rustc flags>...          passed to rustc as they are
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "test" => format!(
            "\
rustyswift test: compile and run test programs

USAGE:
    rustyswift test [--release] [crates] [<file-or-dir>...]     (default: ./tests)
    rustyswift test [--release] [--package-path <dir>]          in a package

A test passes when it exits with status 0 and, if a `<name>.out` file sits next to it, its stdout
equals that file.

OPTIONS:
    --release, -O                optimized build
    --threads <N | auto>         run tasks on the threaded executor with N workers (auto: one per
                                 CPU); a package's `[async] threads` sets it too
    --package-path <dir>         the package directory
{CRATES}    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        ),
        "setup" => "\
rustyswift setup: install the pinned toolchain and the compiler

USAGE:
    rustyswift setup [--bundle <path-or-url>] [--force]

OPTIONS:
    --bundle <path-or-url>       install from this release bundle instead of downloading it
    --force                      download and install again even if this version is installed
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        .to_string(),
        "update" => "\
rustyswift update: resolve the package's git dependencies again

USAGE:
    rustyswift update [--package-path <dir>]

Resolves every git dependency (`{ git = \"…\", version | tag | branch | rev = \"…\" }`) to the
commit its version requirement, tag, branch or revision names now, and records them in
rustyswift.lock. A build reuses a lock file entry while the manifest asks for the same
repository and reference; a new or changed dependency is resolved by that build and recorded.
`--locked` on build, run and test makes the build fail instead of changing the lock file.

OPTIONS:
    --package-path <dir>         the package directory
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain
"
        .to_string(),
        "lsp" => "\
rustyswift lsp: a Language Server Protocol server, for editors

USAGE:
    rustyswift lsp

Speaks the Language Server Protocol over stdin and stdout; an editor starts it. It gives the
outline (document symbols) of a file, the compiler's errors and warnings when a file is opened
or saved (a check without code generation, of the file's module or package), go to definition
and hover (with the types the compiler inferred, after a check without errors).

OPTIONS:
    -h, --help                   print this help
    -V, --version                print the version and the pinned toolchain

ENVIRONMENT:
    RUSTYSWIFT_LSP_LOG=1             log every message to stderr
    RUSTYSWIFTC, RUSTYSWIFT_CACHE_DIR    as for `rustyswift build` (checks use <cache>/lsp, and clean it)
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
        assert_eq!(meta_flag("build", &args(&["a.swift", "--", "--help"])), None);
        // a program's own arguments
        assert_eq!(meta_flag("run", &args(&["app.swift", "--help"])), None);
        assert_eq!(meta_flag("run", &args(&["--release", "-h", "app.swift"])), Some(Meta::Help));
    }

    #[test]
    fn every_command_has_help() {
        for c in ["run", "build", "test", "setup", "lsp"] {
            let t = text(c);
            assert!(t.starts_with(&format!("rustyswift {c}: ")), "{c}");
            assert!(t.contains("-h, --help"), "{c}");
        }
    }
}
