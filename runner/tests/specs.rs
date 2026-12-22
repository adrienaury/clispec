//! Exécute les specs de clispec (`runner/tests/specs/`) avec le binaire compilé,
//! et vérifie que les specs d'exemple du dépôt sont valides.
//!
//! Le CLI testé par ces specs est clispec lui-même. Quand une spec lance un
//! `clispec run` imbriqué, celui-ci exécute `cli-factice`, un CLI de test
//! piloté par ses arguments (`runner/tests/cli-factice/`). Aucun PATH n'est
//! transmis aux tests et le chemin du binaire dépend de la machine : ces specs
//! écrivent donc `__CLI_FACTICE__`, que ce harnais remplace par le chemin
//! absolu de `cli-factice` dans une copie des fichiers.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Marque remplacée par le chemin absolu de `cli-factice`.
const PLACEHOLDER: &str = "__CLI_FACTICE__";

/// Binaire testé : celui de `CLISPEC_BIN` s'il est défini (binaire de release
/// dans la CI), sinon celui que cargo vient de compiler.
fn bin() -> PathBuf {
    let bin = std::env::var_os("CLISPEC_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_clispec")));
    std::path::absolute(&bin).unwrap_or(bin)
}

/// `cli-factice`, compilé par cargo à côté de clispec, dans `examples/`.
///
/// `cargo test` le recompile, mais pas `cargo test --test specs` ni
/// `cargo test own_specs` : absent ou plus ancien que sa source, il est refusé.
fn fake_cli() -> PathBuf {
    let clispec = std::path::absolute(env!("CARGO_BIN_EXE_clispec")).unwrap();
    let name = format!("cli-factice{}", std::env::consts::EXE_SUFFIX);
    let fake = clispec.with_file_name("examples").join(name);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("runner/tests/cli-factice/main.rs");
    let modified = |path: &Path| path.metadata().and_then(|m| m.modified()).ok();
    assert!(
        modified(&fake) >= modified(&source),
        "{} absent ou périmé : lance `cargo test` ou `cargo test -- own_specs`",
        fake.display()
    );
    fake
}

fn clispec() -> Command {
    let mut command = Command::new(bin());
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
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

/// Copie `from` dans `to` en remplaçant la marque par `bin` (chaîne YAML entre guillemets).
fn copy_with_bin(from: &Path, to: &Path, bin: &str) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_with_bin(&entry.path(), &target, bin);
        } else {
            let text = std::fs::read_to_string(entry.path()).unwrap();
            std::fs::write(target, text.replace(PLACEHOLDER, bin)).unwrap();
        }
    }
}

#[test]
fn own_specs() {
    let fake = fake_cli();
    let quoted = serde_json::to_string(&fake.to_string_lossy()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let specs = Path::new(env!("CARGO_MANIFEST_DIR")).join("runner/tests/specs");
    copy_with_bin(&specs, dir.path(), &quoted);
    let mut command = clispec();
    // Lancé depuis la copie : les rapports affichent `20-run.clispec.yaml`,
    // pas le chemin du répertoire temporaire.
    command
        .current_dir(dir.path())
        .args(["run", ".", "--cli"])
        .arg(bin());
    // Sur GitHub Actions, le résumé des specs s'affiche sur la page du job.
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        command.arg("--summary").arg(summary);
    }
    check(&mut command);
}

/// Hors des specs : la sortie attendue est le fichier du dépôt lui-même, qu'une
/// spec devrait recopier en entier.
#[test]
fn schema_is_printed_as_is() {
    let output = clispec().arg("schema").output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema/clispec.schema.json");
    assert_eq!(output.stdout, std::fs::read(file).unwrap());
}

#[test]
fn examples_are_valid() {
    check(clispec().args(["validate", "examples"]));
}
