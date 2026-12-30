use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

static NEXT_SOURCE_ID: AtomicUsize = AtomicUsize::new(0);

struct TemporarySource(PathBuf);

impl TemporarySource {
    fn new(source: &str) -> Self {
        let id = NEXT_SOURCE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "potoo-algobox-test-{}-{id}.algobox",
            std::process::id()
        ));
        let temporary_source = Self(path);
        fs::write(&temporary_source.0, source).expect("write temporary AlgoBox source");
        temporary_source
    }
}

impl Drop for TemporarySource {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn run_cli(source: &str, input: &str) -> Output {
    let source = TemporarySource::new(source);
    let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-algobox"))
        .arg(&source.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start AlgoBox CLI");
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(input.as_bytes())
        .expect("write CLI input");
    child.wait_with_output().expect("wait for AlgoBox CLI")
}

#[test]
fn cli_runs_documented_example_and_matches_exact_stdout() {
    let source = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER 42\nFIN_ALGORITHME\n";
    let output = run_cli(source, "");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"42");
}

#[test]
fn cli_reads_standard_input_and_matches_exact_stdout() {
    let source = "VARIABLES\nvalue EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nLIRE value\nAFFICHER value\nFIN_ALGORITHME\n";
    let output = run_cli(source, "42\n");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"42");
}

#[test]
fn cli_flushes_output_before_waiting_for_interactive_input() {
    let source = TemporarySource::new(
        "VARIABLES\nvalue EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nAFFICHER \"READY\"\nLIRE value\nAFFICHER value\nFIN_ALGORITHME\n",
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-algobox"))
        .arg(&source.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start AlgoBox CLI");
    let mut stdin = child.stdin.take().expect("piped stdin");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let (ready_sender, ready_receiver) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        let mut ready = [0; 5];
        let status = stdout.read_exact(&mut ready);
        let _ = ready_sender.send((status.is_ok(), ready));
        output.extend(ready);
        stdout
            .read_to_end(&mut output)
            .expect("read remaining output");
        output
    });

    let ready = ready_receiver.recv_timeout(Duration::from_secs(3));
    if ready.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("CLI did not flush its first output before waiting for input");
    }
    let (read_succeeded, prefix) = ready.expect("checked above");
    assert!(read_succeeded);
    assert_eq!(&prefix, b"READY");
    stdin.write_all(b"42\n").expect("write interactive input");
    drop(stdin);
    assert!(child.wait().expect("wait for CLI").success());
    assert_eq!(reader.join().expect("join stdout reader"), b"READY42");
}

#[test]
fn cli_executes_reference_feature_and_matches_exact_stdout() {
    let source = "VARIABLES\nvalues EST_DU_TYPE LISTE\ntotal EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nvalues[1] PREND_LA_VALEUR 1:2:3\ntotal PREND_LA_VALEUR ALGOBOX_SOMME(values,1,3)\nAFFICHER total\nFIN_ALGORITHME\n";
    let output = run_cli(source, "");

    assert!(
        output.status.success(),
        "AlgoBox CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"6");
}

#[test]
fn cli_calls_a_function_with_parameters_and_local_variables() {
    let source = "FONCTION doubler(value)\nVARIABLES_FONCTION\nlocal EST_DU_TYPE NOMBRE\nDEBUT_FONCTION\nlocal PREND_LA_VALEUR value * 2\nRENVOYER local\nFIN_FONCTION\nVARIABLES\nresult EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nresult PREND_LA_VALEUR doubler(21)\nAFFICHER* result\nFIN_ALGORITHME\n";
    let output = run_cli(source, "");

    assert!(
        output.status.success(),
        "AlgoBox CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"42\n");
}

#[test]
fn cli_preserves_unicode_substring_positions_and_lengths() {
    let source = "VARIABLES\ntext EST_DU_TYPE CHAINE\nDEBUT_ALGORITHME\ntext PREND_LA_VALEUR \"açã🙂\"\nAFFICHER text.substr(1,2)\nAFFICHER text.substr(-2,2)\nFIN_ALGORITHME\n";
    let output = run_cli(source, "");

    assert!(
        output.status.success(),
        "AlgoBox CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, "çãã🙂".as_bytes());
}

#[test]
fn cli_preserves_unicode_columns_and_string_escapes() {
    let output = run_cli(
        "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER \"á🙂\\nOK\\tEND\"\nFIN_ALGORITHME\n",
        "",
    );
    assert!(
        output.status.success(),
        "AlgoBox CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, "á🙂\nOK\tEND".as_bytes());

    let output = run_cli(
        "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER \"á🙂\" !\nFIN_ALGORITHME\n",
        "",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("3:15:"));
}

#[test]
fn cli_rejects_zero_index_for_list_assignment_without_panicking() {
    let source = "VARIABLES\nvalues EST_DU_TYPE LISTE\nDEBUT_ALGORITHME\nvalues[0] PREND_LA_VALEUR 1:2\nFIN_ALGORITHME\n";
    let output = run_cli(source, "");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr.contains("les indices de liste commencent à 1"),
        "missing index diagnostic: {stderr}"
    );
}

#[test]
fn cli_rejects_malformed_source_with_useful_diagnostic() {
    let output = run_cli("DEBUT_ALGORITHME\nFIN_ALGORITHME\n", "");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr.contains("1:1:"), "missing source location: {stderr}");
    assert!(stderr.contains("VARIABLES"), "missing diagnostic: {stderr}");
}

#[test]
fn indexed_input_and_procedure_style_function_calls_work() {
    let source = "FONCTION f()\nVARIABLES_FONCTION\nDEBUT_FONCTION\nAFFICHER 42\nFIN_FONCTION\nVARIABLES\na EST_DU_TYPE LISTE\nDEBUT_ALGORITHME\na[1] PREND_LA_VALEUR 1\nLIRE a[2]\nAPPELER_FONCTION f()\nAFFICHER a\nFIN_ALGORITHME";
    let output = run_cli(source, "3:4\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"42[1, 3, 4]");
}

#[test]
fn runtime_errors_include_the_statement_location() {
    let output = run_cli(
        "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER 1/0\nFIN_ALGORITHME",
        "",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("3:1:"));
}
