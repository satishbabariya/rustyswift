//! The rustc compiler API stays inside the driver, `rb.rs`, `lower/`, `diagnostics/` and `ide.rs`
//! (`scripts/check-rustc-api.sh`, `docs/maintainers/toolchain-bump.md`).

use std::path::Path;
use std::process::Command;

#[test]
fn rustc_api_only_in_allowed_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("bash").arg(root.join("scripts/check-rustc-api.sh")).output().expect("run scripts/check-rustc-api.sh");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
