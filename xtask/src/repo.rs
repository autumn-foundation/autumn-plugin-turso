//! The tasks of this repository. Each CI step runs one of them.

use crate::{SELF_CHECK, Step, Task};

use std::path::{Path, PathBuf};

use smop::prelude::*;

/// The turso commit of the `tursodb` server (tag v0.8.3).
const TURSO_REV: &str = "607bff9fd0e547a25a97b3bf06e83bcc5d99d53c";

/// The sync tests that must pass. A filter that matches nothing still
/// passes, so the task counts the passes.
const MIN_SYNC_PASSES: u64 = 7;

/// The install root of `tursodb`: `~/tursodb`. CI caches it.
fn tursodb_root() -> PathBuf {
    path::home().join("tursodb")
}

/// Installs `tursodb` at the pinned commit into [`tursodb_root`]. Turso's
/// own crates have warnings, so `RUSTFLAGS` is empty.
fn install_tursodb(_root: &Path) -> Result<()> {
    let root = tursodb_root();
    sh::cargo()
        .args([
            "install",
            "--git",
            "https://github.com/tursodatabase/turso",
            "--rev",
            TURSO_REV,
        ])
        .args(["turso_cli", "--locked", "--root"])
        .arg(&root)
        .env("RUSTFLAGS", "")
        .echo()
        .run()
}

/// The sum of the `N passed` counts in a test log.
fn passes(log: &str) -> u64 {
    log.split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|pair| pair[1].trim_end_matches([';', ',']) == "passed")
        .filter_map(|pair| pair[0].parse::<u64>().ok())
        .sum()
}

/// Runs the ignored sync tests against a local `tursodb`. `TURSODB_BIN`
/// names the server; the default is the one that `install-tursodb` puts in
/// `~/tursodb`.
fn sync_tests(root: &Path) -> Result<()> {
    let bin = std::env::var_os("TURSODB_BIN")
        .map_or_else(|| tursodb_root().join("bin/tursodb"), PathBuf::from);
    let out = sh::cargo()
        .args([
            "test",
            "--locked",
            "--features",
            "sync",
            "--",
            "--ignored",
            "--skip",
            "live_round_trip",
        ])
        .env("TURSODB_BIN", &bin)
        .dir(root)
        .echo()
        .stderr_to_stdout()
        .capture()?;
    let log = out.stdout();
    print!("{log}");
    ensure!(
        out.success(),
        "the sync tests exited with code {}",
        out.code()
    );
    ensure!(!log.contains("test result: FAILED"), "a sync test failed");
    let passed = passes(log);
    println!("passed: {passed}");
    ensure!(
        passed >= MIN_SYNC_PASSES,
        "want at least {MIN_SYNC_PASSES} passes, got {passed}"
    );
    Ok(())
}

/// The tasks, in the order of `cargo xtask list`.
pub const TASKS: &[Task] = &[
    Task {
        name: "fmt",
        about: "Check the format of each crate.",
        steps: &[Step::Cargo(&["fmt", "--all", "--", "--check"])],
    },
    Task {
        name: "clippy",
        about: "Lint each target with default features, then with all features, warnings denied.",
        steps: &[
            Step::Cargo(&[
                "clippy",
                "--locked",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ]),
            Step::Cargo(&[
                "clippy",
                "--locked",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ]),
        ],
    },
    Task {
        name: "self-check",
        about: "Lint and test the xtask crate: the task table and the CI guards.",
        steps: SELF_CHECK,
    },
    Task {
        name: "test",
        about: "Run each test with default features, doc tests too.",
        steps: &[Step::Cargo(&["test", "--locked"])],
    },
    Task {
        name: "test-sync-fts",
        about: "Run each test with the `sync` and `fts` features.",
        steps: &[Step::Cargo(&["test", "--locked", "--features", "sync,fts"])],
    },
    Task {
        name: "install-tursodb",
        about: "Install tursodb (turso v0.8.3) into ~/tursodb for the sync tests.",
        steps: &[Step::Run("install-tursodb", install_tursodb)],
    },
    Task {
        name: "sync-server",
        about: "Run the ignored sync tests against a local tursodb (TURSODB_BIN, default ~/tursodb/bin/tursodb).",
        steps: &[Step::Run("sync-tests", sync_tests)],
    },
    Task {
        name: "doc",
        about: "Build the API docs with warnings denied.",
        steps: &[Step::CmdEnv(
            "warnings",
            &[("RUSTDOCFLAGS", "-D")],
            &[
                "cargo",
                "doc",
                "--locked",
                "--no-deps",
                "--all-features",
                "--features",
                "autumn-web/sqlite",
            ],
        )],
    },
    Task {
        name: "msrv",
        about: "Check each target with all features on the MSRV toolchain (1.97.0).",
        steps: &[Step::Toolchain(
            "1.97.0",
            &["check", "--locked", "--all-targets", "--all-features"],
        )],
    },
];

/// The tasks of `cargo xtask ci`, in the order of the CI jobs.
pub const CI: &[&str] = &[
    "fmt",
    "clippy",
    "self-check",
    "test",
    "test-sync-fts",
    "sync-server",
    "doc",
    "msrv",
];

/// The tasks that only run locally. CI does not run them.
pub const LOCAL: &[&str] = &[];

#[cfg(test)]
mod tests {
    #[test]
    fn passes_sums_each_test_result() {
        let log = "test result: ok. 5 passed; 0 failed\\ntest result: ok. 3 passed; 1 ignored";
        assert_eq!(super::passes(log), 8);
        assert_eq!(super::passes("running 0 tests"), 0);
    }
}
