//! `rustyswift` – the user-facing command-line tool (like `swift` or `cargo`).
//!
//! This binary does not link `rustc_driver` and builds with stable Rust. It locates `rustyswiftc`
//! (the compiler, which links the pinned nightly's `librustc_driver`), points it at the pinned
//! toolchain's libraries and at the rustyswift runtime, and runs it.
//!
//! Installed layout (one directory per version, e.g. `~/.rustyswift/0.1.0/`):
//!
//! ```text
//! bin/rustyswift  bin/rustyswiftc          the CLI and the compiler
//! lib/rustyswift/librustyswift_rt.rlib     the runtime, built by the same rustc as rustyswiftc
//! lib/rustyswift/core-<key>/               the standard library's RustySwift part (`stdlib/`)
//! lib/rustyswift/mt/                       the runtime with the threaded executor (`--threads N`)
//! TOOLCHAIN                        the rustup toolchain rustyswiftc was built with
//! toolchain -> <rustup sysroot>    symlink created by `rustyswift setup` (rustyswiftc's rpath uses it)
//! ```

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::SystemTime;

mod deps;
mod git;
mod help;
mod lsp;
mod package;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The nightly `rustyswiftc` is built with (from `rust-toolchain.toml`).
const TOOLCHAIN: &str = env!("RUSTYSWIFT_TOOLCHAIN");
const TARGET: &str = env!("RUSTYSWIFT_TARGET");
/// Release bundles: `<RELEASES>/v<version>/rustyswift-<version>-<target>.tar.gz`.
const RELEASES: &str = "https://github.com/satishbabariya/rustyswift/releases/download";
const EXE: &str = env::consts::EXE_SUFFIX;

const HELP: &str = "\
rustyswift: Swift syntax, Rust semantics

USAGE:
    rustyswift run [--release] [crates] <file.swift | dir> [args...]
                                                     compile (cached) and run a program
    rustyswift build [--release] [crates] [-o <out>] <file.swift | dir>... [-- <rustc flags>...]
                                                     compile a program to an executable
    rustyswift test [--release] [crates] [<file-or-dir>...]
                                                     run test programs (default: ./tests)
    rustyswift setup [--bundle <path-or-url>] [--force]  install the pinned toolchain and the compiler
    rustyswift lsp                                       a language server for editors (stdin/stdout)
    rustyswift --version                                 print the version and the pinned toolchain
    rustyswift <file.swift> [args...]                   same as `rustyswift run`
    rustyswift <command> --help                          the options of one command

Several files, or a directory, are compiled together as one module.

In a package (a directory with rustyswift.toml, or below one; or --package-path <dir>):
    rustyswift build [--release]                         build the package and its dependencies
    rustyswift run [--release] [args...]                 build, then run the program
    rustyswift test [--release]                          build, then run the programs in tests/
    rustyswift update                                    resolve git dependencies again (rustyswift.lock)
    --locked (build, run, test)                          fail instead of changing rustyswift.lock

    rustyswift.toml:   [package]       name = \"App\"   type = \"bin\" | \"lib\"
                   [dependencies]  Geometry = { path = \"../Geometry\" }
                                   Json = { git = \"https://…\", version = \"^1.0\" }   (or tag, branch, rev)
                   [rust]          deps = \"rust-deps\"   (a Cargo package, as --deps)
    sources in src/, test programs in tests/, output in .build/debug or .build/release

[crates] are Rust crates the program can `import`:
    --deps <Cargo.toml or dir>   build the [dependencies] of a Cargo package with rustyswift's
                                 toolchain and make each one importable
    --extern <name>=<path>       a crate built by the same rustc as rustyswiftc (`.rlib`, `.rmeta`)
    -L <dir>                     where rustc looks for crates (e.g. `-L dependency=<dir>`)
    -D <name>                    (not a crate) set a custom condition: `#if NAME` is true; a
                                 debug build (no --release) also sets `DEBUG`

`rustyswift test` compiles and runs each `.swift` file. A test passes when it exits with
status 0 and, if a `<name>.out` file sits next to it, its stdout equals that file.

ENVIRONMENT:
    RUSTYSWIFT_HOME       install root for `rustyswift setup` (default: ~/.rustyswift)
    RUSTYSWIFTC           use this rustyswiftc instead of searching for one
    RUSTYSWIFT_SYSROOT    use this Rust sysroot instead of asking rustup
    RUSTYSWIFT_CACHE_DIR  where `rustyswift run` and `rustyswift test` keep binaries
";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let result = match args.first().and_then(|a| a.to_str()) {
        None | Some("-h" | "--help" | "help") => {
            print!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        Some("-V" | "--version" | "version") => version(),
        // `rustyswift build --help`, `rustyswift test --version` (#236)
        Some(cmd @ ("run" | "build" | "test" | "setup" | "lsp" | "update")) if let Some(m) = help::meta_flag(cmd, &args[1..]) => match m {
            help::Meta::Help => {
                print!("{}", help::text(cmd));
                Ok(ExitCode::SUCCESS)
            }
            help::Meta::Version => version(),
        },
        Some("run") => run(&args[1..]),
        Some("build") => build(&args[1..]),
        Some("test") => test(&args[1..]),
        Some("setup") => setup(&args[1..]),
        Some("update") => update(&args[1..]),
        Some("lsp") if args.len() == 1 => Ok(lsp::run()),
        Some("lsp") => Err("`rustyswift lsp` takes no arguments; see `rustyswift lsp --help`".to_string()),
        Some(a) if a.ends_with(".swift") => run(&args),
        Some(other) => Err(format!("unknown command `{other}`; see `rustyswift --help`")),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Locating the compiler and the toolchain

#[derive(Clone)]
struct Install {
    rustyswiftc: PathBuf,
    /// The install root (`bin/..`), if rustyswiftc lives in an install layout or a cargo target dir.
    root: Option<PathBuf>,
    toolchain: String,
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).map(PathBuf::from)
}

/// `$RUSTYSWIFT_HOME`, or `~/.rustyswift`.
fn rustyswift_home() -> Result<PathBuf, String> {
    if let Some(h) = env::var_os("RUSTYSWIFT_HOME").filter(|h| !h.is_empty()) {
        return Ok(PathBuf::from(h));
    }
    home_dir().map(|h| h.join(".rustyswift")).ok_or_else(|| "cannot find the home directory; set RUSTYSWIFT_HOME".into())
}

fn exe_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    exe.parent().map(Path::to_path_buf)
}

fn read_toolchain(root: Option<&Path>) -> String {
    root.and_then(|r| std::fs::read_to_string(r.join("TOOLCHAIN")).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| TOOLCHAIN.to_string())
}

/// Search order: `$RUSTYSWIFTC`; `rustyswiftc` next to this executable (an install's `bin/`, or a cargo
/// target dir); `$RUSTYSWIFT_HOME/<version>/bin/rustyswiftc` (where `rustyswift setup` installs).
fn locate() -> Result<Install, String> {
    let rustyswiftc_name = format!("rustyswiftc{EXE}");
    if let Some(p) = env::var_os("RUSTYSWIFTC").filter(|p| !p.is_empty()) {
        let rustyswiftc = PathBuf::from(p);
        let root = rustyswiftc.canonicalize().ok().and_then(|c| c.parent()?.parent().map(Path::to_path_buf));
        let toolchain = read_toolchain(root.as_deref());
        return Ok(Install { rustyswiftc, root, toolchain });
    }
    if let Some(dir) = exe_dir()
        && dir.join(&rustyswiftc_name).is_file()
    {
        let root = dir.parent().map(Path::to_path_buf);
        let toolchain = read_toolchain(root.as_deref());
        return Ok(Install { rustyswiftc: dir.join(&rustyswiftc_name), root, toolchain });
    }
    let root = rustyswift_home()?.join(VERSION);
    let rustyswiftc = root.join("bin").join(&rustyswiftc_name);
    if rustyswiftc.is_file() {
        let toolchain = read_toolchain(Some(&root));
        return Ok(Install { rustyswiftc, root: Some(root), toolchain });
    }
    Err(format!("cannot find the rustyswift compiler (rustyswiftc {VERSION}); run `rustyswift setup` to install it"))
}

/// The Rust sysroot whose `lib/` holds `librustc_driver`: `$RUSTYSWIFT_SYSROOT`, the install's
/// `toolchain` link, or `rustup run <toolchain> rustc --print sysroot`.
fn sysroot(inst: &Install) -> Result<PathBuf, String> {
    if let Some(s) = env::var_os("RUSTYSWIFT_SYSROOT").filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(s));
    }
    if let Some(root) = &inst.root
        && root.join("toolchain").join("lib").is_dir()
    {
        return Ok(root.join("toolchain"));
    }
    rustup_sysroot(&inst.toolchain)
}

fn rustup_sysroot(toolchain: &str) -> Result<PathBuf, String> {
    let out = Command::new("rustup")
        .args(["run", toolchain, "rustc", "--print", "sysroot"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run rustup ({e}); install rustup from https://rustup.rs, then run `rustyswift setup`"))?;
    if !out.status.success() {
        return Err(format!(
            "the Rust toolchain `{toolchain}` is not available; run `rustyswift setup`\n{}",
            String::from_utf8_lossy(&out.stderr).trim_end()
        ));
    }
    Ok(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// A `rustyswiftc` command that finds `librustc_driver` and the runtime regardless of rpaths.
fn rustyswiftc(inst: &Install) -> Result<Command, String> {
    let sysroot = sysroot(inst)?;
    let mut cmd = Command::new(&inst.rustyswiftc);
    let (var, libdir) = if cfg!(windows) {
        ("PATH", sysroot.join("bin"))
    } else if cfg!(target_os = "macos") {
        ("DYLD_LIBRARY_PATH", sysroot.join("lib"))
    } else {
        ("LD_LIBRARY_PATH", sysroot.join("lib"))
    };
    let mut paths = vec![libdir];
    if let Some(old) = env::var_os(var) {
        paths.extend(env::split_paths(&old));
    }
    cmd.env(var, env::join_paths(paths).map_err(|e| e.to_string())?);
    if env::var_os("RUSTYSWIFT_RT_DIR").is_none()
        && let Some(root) = &inst.root
    {
        let rt = root.join("lib").join("rustyswift");
        if rt.join("librustyswift_rt.rlib").is_file() {
            cmd.env("RUSTYSWIFT_RT_DIR", rt);
        }
    }
    Ok(cmd)
}

// ---------------------------------------------------------------------------------------------
// Commands

fn version() -> Result<ExitCode, String> {
    println!("rustyswift {VERSION} (toolchain {TOOLCHAIN}, {TARGET})");
    match locate() {
        Ok(inst) => println!("rustyswiftc: {} (toolchain {})", inst.rustyswiftc.display(), inst.toolchain),
        Err(_) => println!("rustyswiftc: not installed (run `rustyswift setup`)"),
    }
    Ok(ExitCode::SUCCESS)
}

fn is_source(a: &OsStr) -> bool {
    Path::new(a).extension().is_some_and(|e| e == "swift")
}

/// Compile the module made of `srcs` (files or directories) to `out`. Diagnostics go straight
/// to our stderr.
fn compile(inst: &Install, srcs: &[PathBuf], out: &Path, release: bool, extra: &[OsString]) -> Result<bool, String> {
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut cmd = rustyswiftc(inst)?;
    cmd.args(srcs).arg("-o").arg(out);
    cmd.arg(if release { "-O" } else { "-g" });
    cmd.args(extra);
    let status = cmd.status().map_err(|e| format!("cannot run {}: {e}", inst.rustyswiftc.display()))?;
    Ok(status.success())
}

fn cache_dir() -> PathBuf {
    if let Some(d) = env::var_os("RUSTYSWIFT_CACHE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    if let Some(d) = env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(d).join("rustyswift");
    }
    match home_dir() {
        Some(h) if cfg!(target_os = "macos") => h.join("Library/Caches/rustyswift"),
        Some(h) => h.join(".cache/rustyswift"),
        None => env::temp_dir().join("rustyswift-cache"),
    }
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Compile into the cache unless an up-to-date binary is already there. Returns the binary,
/// or `None` if compilation failed (diagnostics were printed).
fn compile_cached(inst: &Install, src: &Path, release: bool, extra: &[OsString]) -> Result<Option<PathBuf>, String> {
    use std::hash::{Hash, Hasher};
    let canon = src.canonicalize().map_err(|e| format!("cannot open {}: {e}", src.display()))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    canon.hash(&mut h);
    inst.rustyswiftc.hash(&mut h);
    extra.hash(&mut h);
    let stem = canon.file_stem().and_then(|s| s.to_str()).unwrap_or("main");
    let out = cache_dir().join(if release { "release" } else { "debug" }).join(format!("{stem}-{:016x}{EXE}", h.finish()));
    // a directory is a multi-file module: every file in it counts
    let mut inputs = vec![];
    if canon.is_dir() {
        collect_sources(&canon, &mut inputs)?;
    } else {
        inputs.push(canon.clone());
    }
    inputs.push(inst.rustyswiftc.clone());
    inputs.extend(extern_files(extra).map(Path::to_path_buf));
    if is_fresh(&out, &inputs) || compile(inst, std::slice::from_ref(&canon), &out, release, extra)? { Ok(Some(out)) } else { Ok(None) }
}

/// Is `out` newer than every input?
fn is_fresh(out: &Path, inputs: &[PathBuf]) -> bool {
    mtime(out).is_some_and(|o| inputs.iter().all(|i| mtime(i).is_some_and(|m| o > m)))
}

/// The files named by `--extern name=path` flags.
fn extern_files(flags: &[OsString]) -> impl Iterator<Item = &Path> {
    flags.windows(2).filter(|w| w[0] == "--extern").filter_map(|w| w[1].to_str()?.split_once('=').map(|(_, p)| Path::new(p)))
}

/// `--deps`, `--extern` and `-L` (see `HELP`), collected while parsing a command line.
#[derive(Default)]
struct Crates {
    deps: Vec<PathBuf>,
    flags: Vec<OsString>,
}

impl Crates {
    /// If `a` is one of our flags, consume it (and its value from `it`). `Ok(false)`: not ours.
    fn take<'a>(&mut self, a: &'a OsStr, it: &mut impl Iterator<Item = &'a OsString>) -> Result<bool, String> {
        let s = a.to_str().unwrap_or("");
        let mut value = |flag: &str| it.next().cloned().ok_or(format!("`{flag}` needs a value"));
        match s {
            "--deps" => self.deps.push(PathBuf::from(value(s)?)),
            "--extern" | "-L" => {
                let v = value(s)?;
                self.flags.extend([s.into(), v]);
            }
            _ if s.starts_with("--deps=") => self.deps.push(PathBuf::from(&s["--deps=".len()..])),
            _ if s.starts_with("--extern=") => self.flags.extend(["--extern".into(), s["--extern=".len()..].into()]),
            _ if s.starts_with("-L") => self.flags.extend(["-L".into(), s[2..].into()]),
            // a custom condition of `#if` (the program's module only, not its dependencies)
            "-D" => {
                let v = value(s)?;
                self.flags.extend([s.into(), v]);
            }
            _ if s.starts_with("-D") => self.flags.extend(["-D".into(), s[2..].into()]),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The rustyswiftc flags: build each `--deps` package first.
    fn resolve(self, inst: &Install, release: bool) -> Result<Vec<OsString>, String> {
        let mut flags = vec![];
        for d in &self.deps {
            flags.extend(deps::flags(d, &inst.toolchain, release)?);
        }
        flags.extend(self.flags);
        Ok(flags)
    }
}

/// `rustyswift run [--release] <file.swift | dir> [args...]`: everything after the program goes to
/// it. Without a program, in a package (`rustyswift.toml`): build the package and run it.
fn run(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: rustyswift run [--release] [--threads <N | auto>] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] [<file.swift> | <dir>] [args...]";
    let mut release = false;
    let mut threads = None;
    let mut crates = Crates::default();
    let mut package_path = None;
    let mut it = args.iter();
    let mut i = 0;
    let mut program = None;
    while let Some(a) = it.next() {
        if is_source(a) || Path::new(a).is_dir() {
            program = Some(i);
            break;
        }
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            // the lock file must not change (`git.rs`)
            Some("--locked") => git::set_mode(git::Mode::Locked),
            Some("--package-path") => package_path = Some(PathBuf::from(it.next().ok_or(format!("`--package-path` needs a value\n{USAGE}"))?)),
            Some("--threads") => threads = Some(package::parse_threads(it.next().map(|v| v.as_os_str()))?),
            Some("--") => {
                i = args.len() - it.len();
                break;
            }
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            _ if package::find(package_path.as_deref()).is_some() => break, // the package program's arguments
            _ => return Err(format!("unexpected argument `{}`\n{USAGE}", a.to_string_lossy())),
        }
        i = args.len() - it.len();
    }
    let inst = locate()?;
    let Some(p) = program else {
        // a package
        let Some(dir) = package::find(package_path.as_deref()) else {
            return Err(format!("no `.swift` file given, and no {} here\n{USAGE}", package::MANIFEST));
        };
        let m = package::Manifest::load(&dir)?;
        if m.kind == package::Kind::Lib {
            return Err(format!("`{}` is a library package (type = \"lib\"); `rustyswift run` needs a program", m.name));
        }
        let Some(bin) = build_package(&inst, &dir, release, crates, threads)? else {
            return Ok(ExitCode::from(1));
        };
        let mut cmd = Command::new(&bin);
        cmd.args(&args[i..]);
        return exec(cmd);
    };
    let src = &args[p];
    let mut extra = crates.resolve(&inst, release)?;
    push_threads(&mut extra, threads);
    let Some(bin) = compile_cached(&inst, Path::new(src), release, &extra)? else {
        return Ok(ExitCode::from(1));
    };
    let mut cmd = Command::new(&bin);
    cmd.arg0(src).args(&args[p + 1..]);
    exec(cmd)
}

/// Build a package and its dependencies (`package.rs`). Returns the root package's output, or
/// `None` if a compilation failed (diagnostics were printed).
/// `rustyswift update [--package-path <dir>]`: resolve every git dependency again and rewrite
/// `rustyswift.lock`.
fn update(args: &[OsString]) -> Result<ExitCode, String> {
    let mut explicit = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--package-path") => explicit = Some(PathBuf::from(it.next().ok_or("`--package-path` needs a value")?)),
            _ => return Err(format!("unexpected argument `{}`; see `rustyswift update --help`", a.to_string_lossy())),
        }
    }
    let dir = package::find(explicit.as_deref()).ok_or(format!("no {} here or in a parent directory", package::MANIFEST))?;
    let root = package::Manifest::load(&dir)?;
    git::set_mode(git::Mode::Update);
    package::plan(&root, false, &mut |_: &Path| Ok(vec![]))?;
    eprintln!("     Updated {}", dir.join(git::LOCK).display());
    Ok(ExitCode::SUCCESS)
}

/// `--threads N` for rustyswiftc, when asked for.
fn push_threads(flags: &mut Vec<OsString>, threads: Option<usize>) {
    if let Some(n) = threads {
        flags.push("--threads".into());
        flags.push(package::threads_arg(n).into());
    }
}

/// `threads`: `--threads N` on the command line, over the manifest's `[async] threads`.
fn build_package(inst: &Install, dir: &Path, release: bool, crates: Crates, threads: Option<usize>) -> Result<Option<PathBuf>, String> {
    let mut root = package::Manifest::load(dir)?;
    if threads.is_some() {
        root.threads = threads;
    }
    let toolchain = inst.toolchain.clone();
    let steps = package::plan(&root, release, &mut |c: &Path| deps::flags(c, &toolchain, release))?;
    let extra = crates.resolve(inst, release)?;
    let n = steps.len();
    let Some(last) = steps.last() else { return Ok(None) };
    let last_out = last.out.clone();
    // Another build of a package these steps build (this package's, or another package that
    // shares a dependency) must not interleave with this one: the output and its fingerprint
    // are written as one. Each output has a lock file, taken in one order by every build.
    let _locks = lock_outputs(steps.iter().map(|s| s.out.as_path()))?;
    let jobs = build_jobs();
    let incremental = package::build_dir(&root.dir, release).join("incremental");
    // Independent packages compile in parallel, up to `jobs` at once; each starts once its
    // dependencies are built. A debug build is incremental (rustc's `-C incremental`), as with
    // Cargo: a rebuild after a small change reuses most of the previous one.
    let mut state: Vec<Option<bool>> = vec![None; n]; // None: to do; Some(ok): finished
    let mut started = vec![false; n];
    let mut stamps: Vec<Option<(PathBuf, String)>> = vec![None; n];
    let mut failed = false;
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<bool, String>)>();
    let mut running = 0;
    let parallel = jobs > 1 && n > 1;
    loop {
        if !failed {
            for k in 0..n {
                if running >= jobs {
                    break;
                }
                if started[k] || !steps[k].deps.iter().all(|&d| state[d] == Some(true)) {
                    continue;
                }
                started[k] = true;
                let step = &steps[k];
                let mut inputs = step.inputs.clone();
                inputs.push(inst.rustyswiftc.clone());
                let mut flags = step.flags.clone();
                if k + 1 == n {
                    flags.extend(extra.iter().cloned()); // command-line crates are for the root package
                }
                if !release {
                    flags.push("-C".into());
                    flags.push(format!("incremental={}", incremental.join(&step.manifest.name).display()).into());
                    flags.push("-C".into());
                    flags.push(format!("codegen-units={DEBUG_CODEGEN_UNITS}").into());
                }
                // the inputs' times are not enough: a dependency can move to another checkout
                // whose files are older than the last build (`git.rs`), or change its flags
                let stamp = fingerprint(&inputs, &flags);
                let stamp_file = fingerprint_file(&step.out);
                if is_fresh(&step.out, &inputs) && std::fs::read_to_string(&stamp_file).is_ok_and(|s| s == stamp) {
                    state[k] = Some(true);
                    continue;
                }
                let _ = std::fs::remove_file(&stamp_file);
                stamps[k] = Some((stamp_file, stamp));
                eprintln!("   Compiling {} ({})", step.manifest.name, step.manifest.location().display());
                let srcs = [step.manifest.src.clone()];
                let out = step.out.clone();
                let inst = inst.clone();
                let tx = tx.clone();
                running += 1;
                std::thread::spawn(move || {
                    let r = compile_job(&inst, &srcs, &out, release, &flags, parallel);
                    let _ = tx.send((k, r));
                });
            }
        }
        if running == 0 {
            break;
        }
        let (k, r) = rx.recv().map_err(|e| e.to_string())?;
        running -= 1;
        match r {
            Ok(ok) => {
                state[k] = Some(ok);
                failed |= !ok;
                if ok && let Some((file, stamp)) = stamps[k].take() {
                    let _ = std::fs::write(file, stamp);
                }
            }
            Err(e) => {
                // let the other jobs finish, then report
                while running > 0 {
                    let _ = rx.recv();
                    running -= 1;
                }
                return Err(e);
            }
        }
    }
    if failed || state.iter().any(|s| *s != Some(true)) {
        return Ok(None);
    }
    Ok(Some(last_out))
}

/// The codegen units of a package's debug build. An incremental build otherwise splits a crate
/// into up to 256, so that an edit re-optimizes little; but a debug build barely optimizes, and
/// with 32 a clean build of a large module is about 10% faster while a rebuild after an edit
/// takes as long (`scripts/compile-bench.sh`; fewer units, 8 or 4, make that rebuild slower).
/// A release build keeps rustc's default.
const DEBUG_CODEGEN_UNITS: usize = 32;

/// Exclusive locks on `<out>.lock` for each output, held until dropped.
pub(crate) fn lock_outputs<'a>(outs: impl Iterator<Item = &'a Path>) -> Result<Vec<std::fs::File>, String> {
    let mut paths: Vec<PathBuf> = outs
        .map(|o| {
            let mut name = o.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            name.push(".lock");
            o.with_file_name(name)
        })
        .collect();
    paths.sort();
    paths.dedup();
    let mut held = vec![];
    for p in paths {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
        }
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&p).map_err(|e| format!("cannot open {}: {e}", p.display()))?;
        match f.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                eprintln!("    Blocking waiting for another build ({})", p.display());
                f.lock().map_err(|e| format!("cannot lock {}: {e}", p.display()))?;
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(format!("cannot lock {}: {e}", p.display())),
        }
        held.push(f);
    }
    Ok(held)
}

/// What a package build depends on besides the inputs' contents: which files, and the flags
/// (but not where incremental state is kept, or the debug build's codegen units, which do not
/// change what the output does; the editor's builds, without them, agree with the command line's).
pub(crate) fn fingerprint(inputs: &[PathBuf], flags: &[OsString]) -> String {
    let mut s = String::new();
    for i in inputs {
        s.push_str(&i.display().to_string());
        s.push('\n');
    }
    let mut it = flags.iter().peekable();
    while let Some(f) = it.next() {
        if f == "-C" && it.peek().is_some_and(|n| n.to_string_lossy().starts_with("incremental=") || n.to_string_lossy().starts_with("codegen-units=")) {
            it.next();
            continue;
        }
        s.push_str(&f.to_string_lossy());
        s.push('\n');
    }
    s
}

pub(crate) fn fingerprint_file(out: &Path) -> PathBuf {
    let mut name = out.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".fingerprint");
    out.with_file_name(name)
}

/// How many packages compile at once: `RUSTYSWIFT_JOBS`, or the machine's parallelism.
fn build_jobs() -> usize {
    env::var("RUSTYSWIFT_JOBS")
        .ok()
        .and_then(|j| j.parse::<usize>().ok())
        .filter(|&j| j > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// One package's compilation. With other jobs running, its diagnostics are collected and
/// printed in one piece when it finishes (in color when stderr is a terminal), so two
/// packages' errors never interleave.
fn compile_job(inst: &Install, srcs: &[PathBuf], out: &Path, release: bool, extra: &[OsString], captured: bool) -> Result<bool, String> {
    if !captured {
        return compile(inst, srcs, out, release, extra);
    }
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut cmd = rustyswiftc(inst)?;
    cmd.args(srcs).arg("-o").arg(out);
    cmd.arg(if release { "-O" } else { "-g" });
    cmd.args(extra);
    if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        cmd.args(["--color", "always"]);
    }
    let output = cmd.stdin(Stdio::null()).output().map_err(|e| format!("cannot run {}: {e}", inst.rustyswiftc.display()))?;
    {
        use std::io::Write;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(&output.stdout);
        let _ = err.write_all(&output.stderr);
    }
    Ok(output.status.success())
}

trait Arg0 {
    fn arg0(&mut self, a: &OsStr) -> &mut Self;
}
impl Arg0 for Command {
    #[cfg(unix)]
    fn arg0(&mut self, a: &OsStr) -> &mut Self {
        std::os::unix::process::CommandExt::arg0(self, a)
    }
    #[cfg(not(unix))]
    fn arg0(&mut self, _: &OsStr) -> &mut Self {
        self
    }
}

#[cfg(unix)]
fn exec(mut cmd: Command) -> Result<ExitCode, String> {
    let err = std::os::unix::process::CommandExt::exec(&mut cmd);
    Err(format!("cannot run {}: {err}", cmd.get_program().to_string_lossy()))
}

#[cfg(not(unix))]
fn exec(mut cmd: Command) -> Result<ExitCode, String> {
    let status = cmd.status().map_err(|e| format!("cannot run {}: {e}", cmd.get_program().to_string_lossy()))?;
    Ok(ExitCode::from(status.code().unwrap_or(1) as u8))
}

/// `rustyswift build [--release] [-o out] <file.swift | dir>... [-- rustc flags...]`; without
/// sources, in a package: build the package.
fn build(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: rustyswift build [--release] [--threads <N | auto>] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] [-o <out>] [<file.swift> | <dir>]... [-- <rustc flags>...]";
    let (mut release, mut out, mut srcs, mut extra) = (false, None, Vec::new(), Vec::new());
    let mut threads = None;
    let mut crates = Crates::default();
    let mut package_path = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            // the lock file must not change (`git.rs`)
            Some("--locked") => git::set_mode(git::Mode::Locked),
            Some("-o") => out = Some(PathBuf::from(it.next().ok_or(format!("`-o` needs a value\n{USAGE}"))?)),
            Some("--threads") => threads = Some(package::parse_threads(it.next().map(|v| v.as_os_str()))?),
            Some("--package-path") => package_path = Some(PathBuf::from(it.next().ok_or(format!("`--package-path` needs a value\n{USAGE}"))?)),
            Some("--") => {
                extra.extend(it.by_ref().cloned());
            }
            _ if is_source(a) || Path::new(a).is_dir() => srcs.push(PathBuf::from(a)),
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            _ => return Err(format!("unexpected argument `{}`\n{USAGE}", a.to_string_lossy())),
        }
    }
    let inst = locate()?;
    if srcs.is_empty() {
        let Some(dir) = package::find(package_path.as_deref()) else {
            return Err(format!("no `.swift` file given, and no {} here\n{USAGE}", package::MANIFEST));
        };
        if out.is_some() || !extra.is_empty() {
            return Err("`-o` and rustc flags are not supported when building a package".into());
        }
        return Ok(match build_package(&inst, &dir, release, crates, threads)? {
            Some(out) => {
                eprintln!("    Finished {}", out.display());
                ExitCode::SUCCESS
            }
            None => ExitCode::from(1),
        });
    }
    let out = out.unwrap_or_else(|| {
        let first = srcs[0].canonicalize().unwrap_or_else(|_| srcs[0].clone());
        let stem = if srcs.len() == 1 && !first.is_dir() { first.file_stem() } else if first.is_dir() { first.file_name() } else { None };
        let mut name = stem.map(OsStr::to_os_string).unwrap_or_else(|| "main".into());
        name.push(EXE);
        PathBuf::from(name)
    });
    let mut flags = crates.resolve(&inst, release)?;
    push_threads(&mut flags, threads);
    flags.extend(extra);
    Ok(if compile(&inst, &srcs, &out, release, &flags)? { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

fn collect_sources(p: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if p.is_dir() {
        let mut entries: Vec<PathBuf> =
            std::fs::read_dir(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for e in entries {
            if e.is_dir() || is_source(e.as_os_str()) {
                collect_sources(&e, out)?;
            }
        }
        Ok(())
    } else if p.is_file() {
        out.push(p.to_path_buf());
        Ok(())
    } else {
        Err(format!("no such file or directory: {}", p.display()))
    }
}

/// `rustyswift test [--release] [paths...]`: compile and run each program; see `HELP`. In a package
/// without paths: build the package, then run its `tests/`, which can `import` a library package.
fn test(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: rustyswift test [--release] [--threads <N | auto>] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] [<file-or-dir>...]";
    let mut release = false;
    let mut threads = None;
    let mut paths = Vec::new();
    let mut crates = Crates::default();
    let mut package_path = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            // the lock file must not change (`git.rs`)
            Some("--locked") => git::set_mode(git::Mode::Locked),
            Some("--package-path") => package_path = Some(PathBuf::from(it.next().ok_or(format!("`--package-path` needs a value\n{USAGE}"))?)),
            Some("--threads") => threads = Some(package::parse_threads(it.next().map(|v| v.as_os_str()))?),
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            Some(s) if s.starts_with('-') => return Err(format!("unexpected argument `{s}`\n{USAGE}")),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    let inst = locate()?;
    let mut extra = vec![];
    let pkg = if paths.is_empty() { package::find(package_path.as_deref()) } else { None };
    if let Some(dir) = &pkg {
        let mut m = package::Manifest::load(dir)?;
        if threads.is_some() {
            m.threads = threads;
        }
        let toolchain = inst.toolchain.clone();
        let steps = package::plan(&m, release, &mut |c: &Path| deps::flags(c, &toolchain, release))?;
        let Some(out) = build_package(&inst, dir, release, Crates::default(), threads)? else {
            return Ok(ExitCode::from(1));
        };
        // the tests see the package's own crates, and the package itself if it is a library
        let root = steps.last().ok_or("empty build plan")?;
        let mut w = root.flags.iter();
        while let Some(f) = w.next() {
            if f == "--crate-name" || f == "--crate-type" {
                w.next();
                continue;
            }
            extra.push(f.clone());
        }
        if m.kind == package::Kind::Lib {
            extra.push("--extern".into());
            extra.push(format!("{}={}", m.name, out.display()).into());
        }
        let tests = m.tests();
        if tests.is_empty() {
            println!("no tests in {}", dir.join("tests").display());
            return Ok(ExitCode::SUCCESS);
        }
        paths = tests;
    } else if paths.is_empty() {
        if !Path::new("tests").is_dir() {
            return Err("no test paths given and no `tests` directory here\nusage: rustyswift test [--release] [<file-or-dir>...]".into());
        }
        paths.push("tests".into());
    }
    let mut files = Vec::new();
    for p in &paths {
        collect_sources(p, &mut files)?;
    }
    extra.extend(crates.resolve(&inst, release)?);
    if pkg.is_none() {
        push_threads(&mut extra, threads);
    }

    let (mut passed, mut failed) = (0, Vec::new());
    for f in &files {
        let name = f.display().to_string();
        let verdict = match compile_cached(&inst, f, release, &extra)? {
            None => Err("does not compile".to_string()),
            Some(bin) => {
                let out = Command::new(&bin).stdin(Stdio::null()).output().map_err(|e| format!("cannot run {}: {e}", bin.display()))?;
                let expected = std::fs::read(f.with_extension("out")).ok();
                if !out.status.success() {
                    std::io::Write::write_all(&mut std::io::stderr(), &out.stderr).ok();
                    Err(format!("exited with {}", out.status))
                } else if expected.as_ref().is_some_and(|e| *e != out.stdout) {
                    Err(format!("stdout differs from {}", f.with_extension("out").display()))
                } else {
                    Ok(())
                }
            }
        };
        match verdict {
            Ok(()) => {
                passed += 1;
                println!("ok   {name}");
            }
            Err(why) => {
                println!("FAIL {name}: {why}");
                failed.push(name);
            }
        }
    }
    println!("test result: {passed} passed, {} failed", failed.len());
    Ok(if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

// ---------------------------------------------------------------------------------------------
// Setup (modelled on `cargo kani setup`)

fn run_checked(cmd: &mut Command, what: &str) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("cannot run {what}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what} failed ({status})")) }
}

/// `rustyswift setup [--bundle <path-or-url>] [--force]`
///
/// 1. Find or fetch the compiler: if this `rustyswift` sits next to a `rustyswiftc` (an installed
///    bundle or `scripts/install.sh`), use that install. Otherwise download the release bundle
///    for this version and target (or use `--bundle`) and unpack it into `~/.rustyswift/<version>/`.
/// 2. `rustup toolchain install <pinned nightly> --profile minimal`. `rustyswiftc` needs only the
///    toolchain's `librustc_driver` and the standard library; `rustc-dev` is for building it.
/// 3. Link `<install>/toolchain` to that toolchain's sysroot (rustyswiftc's rpath looks there),
///    and for a downloaded bundle link `~/.rustyswift/bin/{rustyswift,rustyswiftc}`.
/// 4. Compile and run a hello world.
fn setup(args: &[OsString]) -> Result<ExitCode, String> {
    let (mut bundle, mut force) = (None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--bundle") => bundle = Some(it.next().ok_or("`--bundle` needs a path or URL")?.to_string_lossy().into_owned()),
            Some("--force") => force = true,
            _ => return Err(format!("unexpected argument `{}`\nusage: rustyswift setup [--bundle <path-or-url>] [--force]", a.to_string_lossy())),
        }
    }
    let rustyswiftc_name = format!("rustyswiftc{EXE}");
    let local = exe_dir().filter(|d| d.join(&rustyswiftc_name).is_file()).and_then(|d| d.parent().map(Path::to_path_buf));
    let home = rustyswift_home()?;
    let (root, downloaded) = match (local, &bundle) {
        (Some(root), None) => {
            println!("using the compiler installed in {}", root.display());
            (root, false)
        }
        _ => {
            let root = home.join(VERSION);
            if root.join("bin").join(&rustyswiftc_name).is_file() && bundle.is_none() && !force {
                println!("rustyswift {VERSION} is already installed in {}", root.display());
            } else {
                let src = bundle.clone().unwrap_or_else(|| format!("{RELEASES}/v{VERSION}/rustyswift-{VERSION}-{TARGET}.tar.gz"));
                install_bundle(&src, &root)?;
            }
            (root, true)
        }
    };

    let toolchain = read_toolchain(Some(&root));
    println!("installing the Rust toolchain {toolchain} with rustup");
    run_checked(Command::new("rustup").args(["toolchain", "install", &toolchain, "--profile", "minimal"]), "rustup toolchain install")?;
    let sysroot = rustup_sysroot(&toolchain)?;
    link(&sysroot, &root.join("toolchain"))?;
    if downloaded {
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).map_err(|e| format!("cannot create {}: {e}", bin.display()))?;
        for name in [format!("rustyswift{EXE}"), rustyswiftc_name.clone()] {
            link(&root.join("bin").join(&name), &bin.join(&name))?;
        }
    }

    // Smoke test.
    let inst = Install { rustyswiftc: root.join("bin").join(&rustyswiftc_name), root: Some(root.clone()), toolchain };
    let tmp = env::temp_dir().join(format!("rustyswift-setup-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let src = tmp.join("hello.swift");
    std::fs::write(&src, "let who = \"rustyswift\"\nprint(\"Hello from \\(who)!\")\n").map_err(|e| e.to_string())?;
    let bin = tmp.join(format!("hello{EXE}"));
    let ok = compile(&inst, std::slice::from_ref(&src), &bin, false, &[])?;
    let out = if ok { Command::new(&bin).output().ok() } else { None };
    std::fs::remove_dir_all(&tmp).ok();
    match out {
        Some(o) if o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "Hello from rustyswift!" => {}
        _ => return Err("the installed compiler failed to build and run a hello world".into()),
    }
    println!("rustyswift {VERSION} is ready: {}", inst.rustyswiftc.display());
    let bin_dir = if downloaded { home.join("bin") } else { root.join("bin") };
    let on_path = env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| d == bin_dir));
    if !on_path && env::var_os("RUSTYSWIFT_NO_PATH_HINT").is_none() {
        println!("add it to your PATH:  export PATH=\"{}:$PATH\"", bin_dir.display());
    }
    Ok(ExitCode::SUCCESS)
}

/// Unpack a release tarball (local path or URL) into `root`, replacing what is there.
fn install_bundle(src: &str, root: &Path) -> Result<(), String> {
    let tmp = env::temp_dir().join(format!("rustyswift-bundle-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let tarball = if src.starts_with("https://") || src.starts_with("http://") {
        let file = tmp.join("bundle.tar.gz");
        println!("downloading {src}");
        run_checked(Command::new("curl").args(["--fail", "--location", "--progress-bar", "--output"]).arg(&file).arg(src), "curl")
            .map_err(|e| format!("{e}\ncould not download the rustyswift {VERSION} bundle for {TARGET}; pass `--bundle <file.tar.gz>`, or build from source with scripts/install.sh"))?;
        file
    } else {
        PathBuf::from(src)
    };
    if root.exists() {
        std::fs::remove_dir_all(root).map_err(|e| format!("cannot remove {}: {e}", root.display()))?;
    }
    std::fs::create_dir_all(root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    println!("unpacking {} into {}", tarball.display(), root.display());
    let r = run_checked(Command::new("tar").arg("-xzf").arg(&tarball).arg("-C").arg(root).arg("--strip-components=1"), "tar");
    std::fs::remove_dir_all(&tmp).ok();
    r?;
    if !root.join("bin").join(format!("rustyswiftc{EXE}")).is_file() {
        return Err(format!("{} is not a rustyswift bundle (no bin/rustyswiftc)", tarball.display()));
    }
    Ok(())
}

/// Replace `link` with a symlink to `target`.
fn link(target: &Path, link: &Path) -> Result<(), String> {
    if link.symlink_metadata().is_ok() {
        std::fs::remove_file(link).map_err(|e| format!("cannot replace {}: {e}", link.display()))?;
    }
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link).map_err(|e| format!("cannot link {}: {e}", link.display()));
    #[cfg(not(unix))]
    {
        let _ = target;
        Ok(()) // no rpath on Windows; `rustyswift` sets PATH instead
    }
}
