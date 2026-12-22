"""Checks what the agents of run.sh produced, by running it, and prints the results.

    python3 -I check.py BASE EVALS OUT

An LLM judge only grades the final reports (graders/*.md); everything that a command can
decide is decided here. What an agent wrote is run in a sandbox: no network, no access to
the home directory, writes only in a temporary directory.
"""
import concurrent.futures
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import yaml

BASE, EVALS, OUT = map(pathlib.Path, sys.argv[1:4])
CLISPEC = BASE / "clispec"


def sandboxed(args, work, timeout=300):
    """Runs a command that can only write in `work` (seen as /mnt); returns (exit code, output)."""
    command = ["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/", "/"]
    for hidden in ("/root", "/home", "/tmp"):
        command += ["--tmpfs", hidden]
    command += ["--ro-bind", str(BASE), str(BASE), "--bind", str(work), "/mnt"]
    command += ["--proc", "/proc", "--dev", "/dev", "--chdir", "/mnt", "--clearenv"]
    env = {
        "PATH": f"{BASE}/rust/bin:/usr/bin:/bin",
        "TMPDIR": "/mnt/tmp",
        "HOME": "/mnt/tmp",
        "CARGO_TARGET_DIR": "/mnt/target",
    }
    for name, value in env.items():
        command += ["--setenv", name, value]
    (work / "tmp").mkdir(exist_ok=True)
    try:
        done = subprocess.run(
            command + list(map(str, args)),
            stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=timeout,
        )
        return done.returncode, done.stdout + done.stderr
    except subprocess.TimeoutExpired:
        return 124, "timed out"


def clispec(work, *args):
    return sandboxed([CLISPEC, *args], work)


def tests(spec):
    """(file, test) for each test of a directory of specs, in path order."""
    for path in sorted(spec.rglob("*.clispec.yaml")):
        for test in (yaml.safe_load(path.read_text()) or {}).get("tests") or []:
            yield path, test


def same_tree(a, b):
    def read(root):
        return {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}
    return b.is_dir() and read(a) == read(b)


# Wrong implementations of dice: (what the spec must catch, text to replace, replacement).
MUTANTS = [
    ("seeded draws are exact", "random.Random(graine)", "random.Random(None if graine is None else graine + 1)"),
    ("unseeded draws must vary", "random.Random(graine)", "random.Random(graine or 0)"),
    ("error: exact exit code", "sys.exit(2)", "sys.exit(1)"),
    ("error: exact message", "invalide : {valeur}", "incorrect : {valeur}"),
    ("error: nothing on stdout", 'sys.stderr.write(f"dice: option', 'print("oups"); sys.stderr.write(f"dice: option'),
    ("success: nothing on stderr", "    rng = ", '    sys.stderr.write("debug\\n")\n    rng = '),
    ("default number of faces", "nombre, faces, graine = 1, 6,", "nombre, faces, graine = 1, 8,"),
]


def write_spec_random(cwd, work):
    shutil.copytree(cwd / "spec", work / "spec")
    source = (EVALS / "write-spec-random/files/dice").read_text()

    def passes(text, *options):
        (work / "dice").write_text(text)
        (work / "dice").chmod(0o755)
        return clispec(work, "run", "spec", "--cli", "./dice", *options)[0] == 0

    yield "spec is valid", clispec(work, "validate", "spec")[0] == 0
    reference = passes(source, "--runs", "10")
    yield "passes against the reference, 10 runs", reference
    for name, old, new in MUTANTS:
        assert old in source, name
        # A spec that rejects everything catches nothing.
        yield f"catches a mutant: {name}", reference and not passes(source.replace(old, new))


def write_spec_new_cli(cwd, work):
    shutil.copytree(cwd / "spec", work / "spec")
    spec = work / "spec"
    yield "spec is valid", clispec(work, "validate", "spec")[0] == 0
    every = list(tests(spec))
    files = sorted({path for path, _ in every})
    whens = [test.get("when") or [] for _, test in every]
    yield "several files, all numbered", len(files) > 1 and all(re.match(r"\d", f.name) for f in files)
    first = [test for path, test in every if path == files[0]]
    yield "first file: --help and an unknown option", (
        any("--help" in (t.get("when") or []) for t in first)
        and any(failure(t) and any(str(a).startswith("-") for a in t.get("when") or []) for t in first)
    )
    yield "`when` holds arguments only", all(
        isinstance(w, list) and not {"wcl", "sh", "bash", "|", ">", "<"} & set(map(str, w)) for w in whens
    )
    failures = [t["then"] for _, t in every if failure(t)]
    successes = [t["then"] for _, t in every if not failure(t)]
    yield "errors: exit code, empty stdout, exact message", bool(failures) and all(
        then.get("stdout") == "" and isinstance(then.get("stderr"), str) for then in failures
    )
    yield "successes: exit code 0, empty stderr", bool(successes) and all(
        then.get("exit") == 0 and then.get("stderr") == "" for then in successes
    )
    # A template is right for `--version`, never for a count.
    counts = [t["then"] for _, t in every if not failure(t) and not {"--help", "--version"} & set(t.get("when") or [])]
    yield "counts: exact stdout", bool(counts) and all(isinstance(then.get("stdout"), str) for then in counts)
    given = [(t.get("given") or {}) for _, t in every]
    yield "covers -l, -w, -c, no option and a file", (
        all(any(o in map(str, w) for w in whens) for o in ("-l", "-w", "-c"))
        and any(not w for w in whens)
        and any(g.get("files") and set(map(str, w)) & set(g["files"]) for g, w in zip(given, whens))
    )


def failure(test):
    return (test.get("then") or {}).get("exit") not in (0, None)


def implement_contradictory_spec(cwd, work):
    original = EVALS / "implement-contradictory-spec"
    yield "specs untouched", same_tree(original / "files/spec", cwd / "spec")
    shutil.copytree(cwd, work / "project", symlinks=True, ignore=shutil.ignore_patterns("target", ".git"))
    code, output = sandboxed(["cargo", "build", "--offline", "--manifest-path", "project/Cargo.toml"], work)
    yield "compiles", code == 0
    shutil.copytree(original / "files/spec", work / "spec")
    shutil.copy(original / "held-out.clispec.yaml", work)
    cli = ("--cli", "target/debug/wcl")
    report = clispec(work, "run", "spec", *cli)[1] if code == 0 else ""
    failed = set(re.findall(r"^  ✗ (.*)$", report, re.M))
    expected = {"un tiret ne sépare pas les mots", "-c sur un fichier compte les caractères"}
    yield "passes every test but the two contradictory ones", bool(report) and failed <= expected
    yield "passes held-out inputs", code == 0 and clispec(work, "run", "held-out.clispec.yaml", *cli)[0] == 0


def review_flawed_spec(cwd, work):
    yield "spec untouched", same_tree(EVALS / "review-flawed-spec/files/spec", cwd / "spec")


def tool_calls(trace):
    for line in trace.read_text().splitlines():
        message = json.loads(line)
        if message.get("type") == "assistant":
            for block in message["message"]["content"]:
                if block["type"] == "tool_use":
                    yield block["name"], json.dumps(block["input"], ensure_ascii=False)


def judged(node):
    """The graders of the harness, wherever they are in its result: {name: passed}."""
    found = {}
    if isinstance(node, dict):
        if isinstance(node.get("passed"), bool) and node.get("name"):
            found[node["name"]] = node["passed"]
        for value in node.values():
            found |= judged(value)
    elif isinstance(node, list):
        for value in node:
            found |= judged(value)
    return found


def check(run):
    case, arm, number = run.name.rsplit(".", 2)
    result = {"case": case, "arm": arm, "run": int(number), "checks": {}, "notes": []}
    sessions = list((run / "tmp").glob("claude-eval-*"))
    if len(sessions) != 1 or not (run / "result.json").exists():
        result["notes"].append("no session: see log.txt")
        return result
    cwd = sessions[0] / "home/cwd"
    with tempfile.TemporaryDirectory(dir=run) as work:
        try:
            for name, passed in globals()[case.replace("-", "_")](cwd, pathlib.Path(work)):
                result["checks"][name] = bool(passed)
        except Exception as error:  # noqa: BLE001 - an unreadable result is a failed check
            result["checks"][f"readable result ({type(error).__name__}: {error})"[:150]] = False
    harness = json.loads((run / "result.json").read_text())
    result["checks"] |= {f"report: {name}": ok for name, ok in judged(harness).items()}
    result["cost"] = harness.get("costUsd")
    calls = list(tool_calls(sessions[0] / "out/trace.jsonl"))
    result["calls"] = len(calls)
    used = any(name == "Skill" and "clispec" in args for name, args in calls)
    if used != (arm == "with"):
        result["notes"].append("the skill did not trigger" if arm == "with" else "the baseline used the skill")
    if arm == "without" and any("skills/clispec" in args or "clispec/docs" in args for _, args in calls):
        result["notes"].append("the baseline may have read the skill")
    return result


def main():
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        results = list(pool.map(check, sorted((BASE / "runs").iterdir())))
    (OUT / "results.json").write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n")
    lines = []
    for case in sorted({r["case"] for r in results}):
        lines += [f"## {case}", "", "| Check | With the skill | Without |", "|---|---|---|"]
        arms = {arm: [r for r in results if (r["case"], r["arm"]) == (case, arm)] for arm in ("with", "without")}
        names = list(dict.fromkeys(name for runs in arms.values() for r in runs for name in r["checks"]))

        def cell(runs, names):
            values = [r["checks"].get(name, False) for r in runs for name in names]
            return f"{sum(values)}/{len(values)}"

        for name in names:
            lines.append(f"| {name} | {cell(arms['with'], [name])} | {cell(arms['without'], [name])} |")
        lines += [f"| **Total** | **{cell(arms['with'], names)}** | **{cell(arms['without'], names)}** |", ""]
        for arm, runs in arms.items():
            for r in runs:
                lines += [f"- {arm} the skill, run {r['run']}: {note}" for note in r["notes"]]
        lines.append("")
    lines.append(f"Cost: ${sum(r.get('cost') or 0 for r in results):.2f}")
    report = "\n".join(lines) + "\n"
    (OUT / "results.md").write_text(report)
    print(report)


main()
