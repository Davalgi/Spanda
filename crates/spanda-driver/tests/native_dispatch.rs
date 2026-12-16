//! Dispatch tests: options the native runtime cannot honour must route to the interpreter.
//!
use spanda_driver::{run_with_source_dispatch, RunOptions};
use spanda_runtime::execution_runtime::ExecutionRuntime;

const HELLO: &str = r#"
robot HelloBot {
  actuator speaker: DifferentialDrive;
  behavior hello() {
    speaker.stop();
  }
}
"#;

/// Without the `llvm` feature dispatch always uses the interpreter, which enforces certify.
#[cfg(feature = "llvm")]
#[test]
fn required_native_with_enforcement_is_an_error() {
    let options = RunOptions {
        execution_runtime: ExecutionRuntime::Native,
        enforce_certify: true,
        ..RunOptions::default()
    };
    let error = run_with_source_dispatch(HELLO, options)
        .expect_err("native mode must not silently skip certification");
    let message = error.to_string();
    assert!(
        message.contains("native runtime required but unavailable"),
        "{message}"
    );
    assert!(message.contains("enforce_certify"), "{message}");
}

#[test]
fn auto_mode_with_recording_runs_interpreter() {
    std::env::set_var("SPANDA_QUIET", "1");
    let options = RunOptions {
        execution_runtime: ExecutionRuntime::Auto,
        record_trace: true,
        ..RunOptions::default()
    };
    let result = run_with_source_dispatch(HELLO, options).expect("interpreter run");
    assert!(
        !result
            .logs
            .iter()
            .any(|line| line.starts_with("runtime: native")),
        "recording run must not use native: {:?}",
        result.logs
    );
}

/// `loop every` never exits on native; run/sim must use the bounded interpreter.
/// Regression for the CI Nightly `mqtt-golden-path` job hanging for 6 hours.
#[test]
fn auto_mode_with_loop_every_terminates() {
    std::env::set_var("SPANDA_QUIET", "1");
    let source = std::fs::read_to_string("../../examples/communication/mqtt_live.sd")
        .expect("mqtt_live example");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let options = RunOptions {
            execution_runtime: ExecutionRuntime::Auto,
            ..RunOptions::default()
        };
        let _ = tx.send(run_with_source_dispatch(&source, options).map(|r| r.logs));
    });
    let logs = rx
        .recv_timeout(std::time::Duration::from_secs(120))
        .expect("run must terminate instead of looping forever")
        .expect("interpreter run");
    assert!(
        !logs.iter().any(|line| line.starts_with("runtime: native")),
        "loop every program must not run on native: {logs:?}"
    );
}
