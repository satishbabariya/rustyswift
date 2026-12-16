//! `tswift` – the user-facing command-line tool (like `swift` or `cargo`).
//!
//! This binary does not link `rustc_driver` and builds with stable Rust. It locates `tswiftc`
//! (the compiler, which links the pinned nightly's `librustc_driver`), points it at the pinned
//! toolchain's libraries and at the tswift runtime, and runs it.
//!
//! Installed layout (one directory per version, e.g. `~/.tswift/0.1.0/`):
//!
//! ```text
//! bin/tswift  bin/tswiftc          the CLI and the compiler
//! lib/tswift/libtswift_rt.rlib     the runtime, built by the same rustc as tswiftc
//! TOOLCHAIN                        the rustup toolchain tswiftc was built with
//! toolchain -> <rustup sysroot>    symlink created by `tswift setup` (tswiftc's rpath uses it)
//! ```

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::SystemTime;

mod deps;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The nightly `tswiftc` is built with (from `rust-toolchain.toml`).
const TOOLCHAIN: &str = env!("TSWIFT_TOOLCHAIN");
const TARGET: &str = env!("TSWIFT_TARGET");
/// Release bundles: `<RELEASES>/v<version>/tswift-<version>-<target>.tar.gz`.
const RELEASES: &str = "https://github.com/satishbabariya/rustyswift/releases/download";
const EXE: &str = env::consts::EXE_SUFFIX;

const HELP: &str = "\
tswift: Swift syntax, Rust semantics

USAGE:
    tswift run [--release] [crates] <file.tswift> [args...]
                                                     compile (cached) and run a program
    tswift build [--release] [crates] [-o <out>] <file.tswift> [-- <rustc flags>...]
                                                     compile a program to an executable
    tswift test [--release] [crates] [<file-or-dir>...]
                                                     run test programs (default: ./tests)
    tswift setup [--bundle <path-or-url>] [--force]  install the pinned toolchain and the compiler
    tswift --version                                 print the version and the pinned toolchain
    tswift <file.tswift> [args...]                   same as `tswift run`

[crates] are Rust crates the program can `import`:
    --deps <Cargo.toml or dir>   build the [dependencies] of a Cargo package with tswift's
                                 toolchain and make each one importable
    --extern <name>=<path>       a crate built by the same rustc as tswiftc (`.rlib`, `.rmeta`)
    -L <dir>                     where rustc looks for crates (e.g. `-L dependency=<dir>`)

`tswift test` compiles and runs each `.tswift` file. A test passes when it exits with
status 0 and, if a `<name>.out` file sits next to it, its stdout equals that file.

ENVIRONMENT:
    TSWIFT_HOME       install root for `tswift setup` (default: ~/.tswift)
    TSWIFTC           use this tswiftc instead of searching for one
    TSWIFT_SYSROOT    use this Rust sysroot instead of asking rustup
    TSWIFT_CACHE_DIR  where `tswift run` and `tswift test` keep binaries
";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let result = match args.first().and_then(|a| a.to_str()) {
        None | Some("-h" | "--help" | "help") => {
            print!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        Some("-V" | "--version" | "version") => version(),
        Some("run") => run(&args[1..]),
        Some("build") => build(&args[1..]),
        Some("test") => test(&args[1..]),
        Some("setup") => setup(&args[1..]),
        Some(a) if a.ends_with(".tswift") => run(&args),
        Some(other) => Err(format!("unknown command `{other}`; see `tswift --help`")),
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

struct Install {
    tswiftc: PathBuf,
    /// The install root (`bin/..`), if tswiftc lives in an install layout or a cargo target dir.
    root: Option<PathBuf>,
    toolchain: String,
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).map(PathBuf::from)
}

/// `$TSWIFT_HOME`, or `~/.tswift`.
fn tswift_home() -> Result<PathBuf, String> {
    if let Some(h) = env::var_os("TSWIFT_HOME").filter(|h| !h.is_empty()) {
        return Ok(PathBuf::from(h));
    }
    home_dir().map(|h| h.join(".tswift")).ok_or_else(|| "cannot find the home directory; set TSWIFT_HOME".into())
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

/// Search order: `$TSWIFTC`; `tswiftc` next to this executable (an install's `bin/`, or a cargo
/// target dir); `$TSWIFT_HOME/<version>/bin/tswiftc` (where `tswift setup` installs).
fn locate() -> Result<Install, String> {
    let tswiftc_name = format!("tswiftc{EXE}");
    if let Some(p) = env::var_os("TSWIFTC").filter(|p| !p.is_empty()) {
        let tswiftc = PathBuf::from(p);
        let root = tswiftc.canonicalize().ok().and_then(|c| c.parent()?.parent().map(Path::to_path_buf));
        let toolchain = read_toolchain(root.as_deref());
        return Ok(Install { tswiftc, root, toolchain });
    }
    if let Some(dir) = exe_dir()
        && dir.join(&tswiftc_name).is_file()
    {
        let root = dir.parent().map(Path::to_path_buf);
        let toolchain = read_toolchain(root.as_deref());
        return Ok(Install { tswiftc: dir.join(&tswiftc_name), root, toolchain });
    }
    let root = tswift_home()?.join(VERSION);
    let tswiftc = root.join("bin").join(&tswiftc_name);
    if tswiftc.is_file() {
        let toolchain = read_toolchain(Some(&root));
        return Ok(Install { tswiftc, root: Some(root), toolchain });
    }
    Err(format!("cannot find the tswift compiler (tswiftc {VERSION}); run `tswift setup` to install it"))
}

/// The Rust sysroot whose `lib/` holds `librustc_driver`: `$TSWIFT_SYSROOT`, the install's
/// `toolchain` link, or `rustup run <toolchain> rustc --print sysroot`.
fn sysroot(inst: &Install) -> Result<PathBuf, String> {
    if let Some(s) = env::var_os("TSWIFT_SYSROOT").filter(|s| !s.is_empty()) {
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
        .map_err(|e| format!("cannot run rustup ({e}); install rustup from https://rustup.rs, then run `tswift setup`"))?;
    if !out.status.success() {
        return Err(format!(
            "the Rust toolchain `{toolchain}` is not available; run `tswift setup`\n{}",
            String::from_utf8_lossy(&out.stderr).trim_end()
        ));
    }
    Ok(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// A `tswiftc` command that finds `librustc_driver` and the runtime regardless of rpaths.
fn tswiftc(inst: &Install) -> Result<Command, String> {
    let sysroot = sysroot(inst)?;
    let mut cmd = Command::new(&inst.tswiftc);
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
    if env::var_os("TSWIFT_RT_DIR").is_none()
        && let Some(root) = &inst.root
    {
        let rt = root.join("lib").join("tswift");
        if rt.join("libtswift_rt.rlib").is_file() {
            cmd.env("TSWIFT_RT_DIR", rt);
        }
    }
    Ok(cmd)
}

// ---------------------------------------------------------------------------------------------
// Commands

fn version() -> Result<ExitCode, String> {
    println!("tswift {VERSION} (toolchain {TOOLCHAIN}, {TARGET})");
    match locate() {
        Ok(inst) => println!("tswiftc: {} (toolchain {})", inst.tswiftc.display(), inst.toolchain),
        Err(_) => println!("tswiftc: not installed (run `tswift setup`)"),
    }
    Ok(ExitCode::SUCCESS)
}

fn is_source(a: &OsStr) -> bool {
    Path::new(a).extension().is_some_and(|e| e == "tswift")
}

/// Compile `src` to `out`. Diagnostics go straight to our stderr.
fn compile(inst: &Install, src: &Path, out: &Path, release: bool, extra: &[OsString]) -> Result<bool, String> {
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut cmd = tswiftc(inst)?;
    cmd.arg(src).arg("-o").arg(out);
    cmd.arg(if release { "-O" } else { "-g" });
    cmd.args(extra);
    let status = cmd.status().map_err(|e| format!("cannot run {}: {e}", inst.tswiftc.display()))?;
    Ok(status.success())
}

fn cache_dir() -> PathBuf {
    if let Some(d) = env::var_os("TSWIFT_CACHE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    if let Some(d) = env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(d).join("tswift");
    }
    match home_dir() {
        Some(h) if cfg!(target_os = "macos") => h.join("Library/Caches/tswift"),
        Some(h) => h.join(".cache/tswift"),
        None => env::temp_dir().join("tswift-cache"),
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
    inst.tswiftc.hash(&mut h);
    extra.hash(&mut h);
    let stem = canon.file_stem().and_then(|s| s.to_str()).unwrap_or("main");
    let out = cache_dir().join(if release { "release" } else { "debug" }).join(format!("{stem}-{:016x}{EXE}", h.finish()));
    let fresh = match (mtime(&out), mtime(&canon), mtime(&inst.tswiftc)) {
        (Some(o), Some(s), Some(c)) => o > s && o > c && extern_files(extra).all(|f| mtime(f).is_some_and(|m| o > m)),
        _ => false,
    };
    if fresh || compile(inst, &canon, &out, release, extra)? { Ok(Some(out)) } else { Ok(None) }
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
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The tswiftc flags: build each `--deps` package first.
    fn resolve(self, inst: &Install, release: bool) -> Result<Vec<OsString>, String> {
        let mut flags = vec![];
        for d in &self.deps {
            flags.extend(deps::flags(d, &inst.toolchain, release)?);
        }
        flags.extend(self.flags);
        Ok(flags)
    }
}

/// `tswift run [--release] file.tswift [args...]`: everything after the file goes to the program.
fn run(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: tswift run [--release] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] <file.tswift> [args...]";
    let mut release = false;
    let mut crates = Crates::default();
    let mut it = args.iter();
    let mut i = 0;
    while let Some(a) = it.next() {
        if is_source(a) {
            break;
        }
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            Some("--") => {}
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            _ => return Err(format!("unexpected argument `{}`\n{USAGE}", a.to_string_lossy())),
        }
        i = args.len() - it.len();
    }
    let Some(src) = args.get(i) else {
        return Err(format!("no `.tswift` file given\n{USAGE}"));
    };
    let inst = locate()?;
    let extra = crates.resolve(&inst, release)?;
    let Some(bin) = compile_cached(&inst, Path::new(src), release, &extra)? else {
        return Ok(ExitCode::from(1));
    };
    let mut cmd = Command::new(&bin);
    cmd.arg0(src).args(&args[i + 1..]);
    exec(cmd)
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

/// `tswift build [--release] [-o out] file.tswift [-- rustc flags...]`
fn build(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: tswift build [--release] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] [-o <out>] <file.tswift> [-- <rustc flags>...]";
    let (mut release, mut out, mut src, mut extra) = (false, None, None, Vec::new());
    let mut crates = Crates::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            Some("-o") => out = Some(PathBuf::from(it.next().ok_or(format!("`-o` needs a value\n{USAGE}"))?)),
            Some("--") => {
                extra.extend(it.by_ref().cloned());
            }
            _ if is_source(a) && src.is_none() => src = Some(PathBuf::from(a)),
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            _ => return Err(format!("unexpected argument `{}`\n{USAGE}", a.to_string_lossy())),
        }
    }
    let src = src.ok_or(format!("no `.tswift` file given\n{USAGE}"))?;
    let out = out.unwrap_or_else(|| {
        let stem = src.file_stem().map(OsStr::to_os_string).unwrap_or_else(|| "main".into());
        let mut name = stem;
        name.push(EXE);
        PathBuf::from(name)
    });
    let inst = locate()?;
    let mut flags = crates.resolve(&inst, release)?;
    flags.extend(extra);
    Ok(if compile(&inst, &src, &out, release, &flags)? { ExitCode::SUCCESS } else { ExitCode::from(1) })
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

/// `tswift test [--release] [paths...]`: compile and run each program; see `HELP`.
fn test(args: &[OsString]) -> Result<ExitCode, String> {
    const USAGE: &str = "usage: tswift test [--release] [--deps <Cargo.toml>] [--extern <name>=<path>] [-L <dir>] [<file-or-dir>...]";
    let mut release = false;
    let mut paths = Vec::new();
    let mut crates = Crates::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--release" | "-O") => release = true,
            _ if crates.take(a, &mut it).map_err(|e| format!("{e}\n{USAGE}"))? => {}
            Some(s) if s.starts_with('-') => return Err(format!("unexpected argument `{s}`\n{USAGE}")),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if paths.is_empty() {
        if !Path::new("tests").is_dir() {
            return Err("no test paths given and no `tests` directory here\nusage: tswift test [--release] [<file-or-dir>...]".into());
        }
        paths.push("tests".into());
    }
    let mut files = Vec::new();
    for p in &paths {
        collect_sources(p, &mut files)?;
    }
    let inst = locate()?;
    let extra = crates.resolve(&inst, release)?;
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

/// `tswift setup [--bundle <path-or-url>] [--force]`
///
/// 1. Find or fetch the compiler: if this `tswift` sits next to a `tswiftc` (an installed
///    bundle or `scripts/install.sh`), use that install. Otherwise download the release bundle
///    for this version and target (or use `--bundle`) and unpack it into `~/.tswift/<version>/`.
/// 2. `rustup toolchain install <pinned nightly> --profile minimal`. `tswiftc` needs only the
///    toolchain's `librustc_driver` and the standard library; `rustc-dev` is for building it.
/// 3. Link `<install>/toolchain` to that toolchain's sysroot (tswiftc's rpath looks there),
///    and for a downloaded bundle link `~/.tswift/bin/{tswift,tswiftc}`.
/// 4. Compile and run a hello world.
fn setup(args: &[OsString]) -> Result<ExitCode, String> {
    let (mut bundle, mut force) = (None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--bundle") => bundle = Some(it.next().ok_or("`--bundle` needs a path or URL")?.to_string_lossy().into_owned()),
            Some("--force") => force = true,
            _ => return Err(format!("unexpected argument `{}`\nusage: tswift setup [--bundle <path-or-url>] [--force]", a.to_string_lossy())),
        }
    }
    let tswiftc_name = format!("tswiftc{EXE}");
    let local = exe_dir().filter(|d| d.join(&tswiftc_name).is_file()).and_then(|d| d.parent().map(Path::to_path_buf));
    let home = tswift_home()?;
    let (root, downloaded) = match (local, &bundle) {
        (Some(root), None) => {
            println!("using the compiler installed in {}", root.display());
            (root, false)
        }
        _ => {
            let root = home.join(VERSION);
            if root.join("bin").join(&tswiftc_name).is_file() && bundle.is_none() && !force {
                println!("tswift {VERSION} is already installed in {}", root.display());
            } else {
                let src = bundle.clone().unwrap_or_else(|| format!("{RELEASES}/v{VERSION}/tswift-{VERSION}-{TARGET}.tar.gz"));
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
        for name in [format!("tswift{EXE}"), tswiftc_name.clone()] {
            link(&root.join("bin").join(&name), &bin.join(&name))?;
        }
    }

    // Smoke test.
    let inst = Install { tswiftc: root.join("bin").join(&tswiftc_name), root: Some(root.clone()), toolchain };
    let tmp = env::temp_dir().join(format!("tswift-setup-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let src = tmp.join("hello.tswift");
    std::fs::write(&src, "let who = \"tswift\"\nprint(\"Hello from \\(who)!\")\n").map_err(|e| e.to_string())?;
    let bin = tmp.join(format!("hello{EXE}"));
    let ok = compile(&inst, &src, &bin, false, &[])?;
    let out = if ok { Command::new(&bin).output().ok() } else { None };
    std::fs::remove_dir_all(&tmp).ok();
    match out {
        Some(o) if o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "Hello from tswift!" => {}
        _ => return Err("the installed compiler failed to build and run a hello world".into()),
    }
    println!("tswift {VERSION} is ready: {}", inst.tswiftc.display());
    let bin_dir = if downloaded { home.join("bin") } else { root.join("bin") };
    let on_path = env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| d == bin_dir));
    if !on_path && env::var_os("TSWIFT_NO_PATH_HINT").is_none() {
        println!("add it to your PATH:  export PATH=\"{}:$PATH\"", bin_dir.display());
    }
    Ok(ExitCode::SUCCESS)
}

/// Unpack a release tarball (local path or URL) into `root`, replacing what is there.
fn install_bundle(src: &str, root: &Path) -> Result<(), String> {
    let tmp = env::temp_dir().join(format!("tswift-bundle-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let tarball = if src.starts_with("https://") || src.starts_with("http://") {
        let file = tmp.join("bundle.tar.gz");
        println!("downloading {src}");
        run_checked(Command::new("curl").args(["--fail", "--location", "--progress-bar", "--output"]).arg(&file).arg(src), "curl")
            .map_err(|e| format!("{e}\ncould not download the tswift {VERSION} bundle for {TARGET}; pass `--bundle <file.tar.gz>`, or build from source with scripts/install.sh"))?;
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
    if !root.join("bin").join(format!("tswiftc{EXE}")).is_file() {
        return Err(format!("{} is not a tswift bundle (no bin/tswiftc)", tarball.display()));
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
        Ok(()) // no rpath on Windows; `tswift` sets PATH instead
    }
}
