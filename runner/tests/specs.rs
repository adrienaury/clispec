//! Exécute les specs de clispec (`tests/specs/`) avec le binaire compilé,
//! et vérifie que les specs d'exemple du dépôt sont valides.

use std::path::PathBuf;
use std::process::Command;

/// Binaire testé : celui de `CLISPEC_BIN` s'il est défini (binaire de release
/// dans la CI), sinon celui que cargo vient de compiler.
fn clispec() -> Command {
    let bin = std::env::var_os("CLISPEC_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_clispec")));
    // Les specs lancent `clispec` par son nom : le binaire compilé passe en tête du PATH.
    let mut paths = vec![bin.parent().unwrap().to_path_buf()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let mut command = Command::new(bin);
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("PATH", std::env::join_paths(paths).unwrap())
        .env("NO_COLOR", "1");
    command
}

fn check(command: &mut Command) {
    let output = command.output().expect("lancement de clispec");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    println!("{stdout}");
}

#[test]
fn own_specs() {
    // Le CLI testé par ces specs est clispec lui-même, trouvé dans le PATH.
    check(clispec().args(["run", "runner/tests/specs", "--cli", "clispec"]));
}

#[test]
fn examples_are_valid() {
    check(clispec().args(["validate", "examples"]));
}
