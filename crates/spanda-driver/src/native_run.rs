//! Native LLVM execution path with interpreter LTS fallback.
//!
//! The native binary only runs the program body: it does not apply certification,
//! policy, kill-switch, security or fault injection, and it returns no state,
//! telemetry, trace or twin data. [`native_unsupported_options`] lists the run
//! options that need the interpreter, so dispatch never drops them silently.
use spanda_interpreter::RunOptions;
use spanda_sir::{SirProgram, SirStmt};

/// Names of the set run options that native execution cannot honour.
///
/// An empty list means the native path may run. Any entry forces the interpreter
/// in `auto` mode and is an error in `native` mode. Services the CLI injects by
/// default (runtime hooks, decision runtime, telemetry sink and so on) and the
/// `trace_source` label are not listed: they are made available, not requested.
pub fn native_unsupported_options(options: &RunOptions) -> Vec<&'static str> {
    let checks: [(bool, &'static str); 28] = [
        // Enforcement and safety controls.
        (options.enforce_certify, "enforce_certify"),
        (options.enforce_policy.is_some(), "enforce_policy"),
        (options.trigger_kill_switch.is_some(), "trigger_kill_switch"),
        (
            options.kill_switch_signature.is_some(),
            "kill_switch_signature",
        ),
        (options.secure_mode, "secure_mode"),
        (!options.official_packages.is_empty(), "official_packages"),
        (
            options
                .module_registry
                .as_ref()
                .is_some_and(|registry| registry.module_count() > 0),
            "module_registry",
        ),
        // Fault injection and test hooks.
        (options.inject_security_faults, "inject_security_faults"),
        (options.inject_health_faults, "inject_health_faults"),
        (
            !options.inbound_comm_messages.is_empty(),
            "inbound_comm_messages",
        ),
        // Recording, tracing, telemetry and twin export (native returns none).
        (options.record_trace, "record_trace"),
        (options.replay_trace, "replay_trace"),
        (options.decision_trace, "decision_trace"),
        (options.trace_scheduler, "trace_scheduler"),
        (options.trace_tasks, "trace_tasks"),
        (options.trace_triggers, "trace_triggers"),
        (options.trace_events, "trace_events"),
        (options.trace_providers, "trace_providers"),
        (options.trace_realtime, "trace_realtime"),
        (options.trace_output.is_some(), "trace_output"),
        (options.twin_export_path.is_some(), "twin_export_path"),
        (options.metrics_json, "metrics_json"),
        (options.persist_telemetry, "persist_telemetry"),
        (options.replay_from_ms.is_some(), "replay_from_ms"),
        // Simulation inputs (native reports a zeroed pose).
        (options.simulation_steps.is_some(), "simulation_steps"),
        (!options.obstacles.is_empty(), "obstacles"),
        (options.initial_pose.is_some(), "initial_pose"),
        (options.entry_behavior.is_some(), "entry_behavior"),
    ];
    checks
        .into_iter()
        .filter_map(|(set, name)| set.then_some(name))
        .collect()
}

/// Statement kinds whose native semantics differ from `spanda run`/`sim`.
///
/// Native codegen targets firmware: `loop every` never exits (the interpreter stops
/// after `max_loop_iterations`), and `publish`/`subscribe` only log, with no
/// transport bridge. `compile-native` keeps those semantics; run/sim dispatch uses
/// this list to stay on the interpreter.
pub fn native_unsupported_statements(sir: &SirProgram) -> Vec<&'static str> {
    fn visit(stmts: &[SirStmt], found: &mut Vec<&'static str>) {
        for stmt in stmts {
            let (label, children): (Option<&'static str>, Vec<&[SirStmt]>) = match stmt {
                SirStmt::LoopEvery { body, .. } => (Some("loop every"), vec![body.as_slice()]),
                SirStmt::Publish { .. } => (Some("publish"), Vec::new()),
                SirStmt::Subscribe { .. } => (Some("subscribe"), Vec::new()),
                SirStmt::IfBool {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfVar {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfCompareBool {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfNotVar {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfCompareDouble {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfScanDistanceCompare {
                    then_body,
                    else_body,
                    ..
                }
                | SirStmt::IfRuntime {
                    then_body,
                    else_body,
                    ..
                } => {
                    let mut bodies = vec![then_body.as_slice()];
                    if let Some(body) = else_body {
                        bodies.push(body.as_slice());
                    }
                    (None, bodies)
                }
                SirStmt::MatchEnumUnit { arms, .. } => {
                    (None, arms.iter().map(|arm| arm.body.as_slice()).collect())
                }
                _ => (None, Vec::new()),
            };
            if let Some(label) = label {
                if !found.contains(&label) {
                    found.push(label);
                }
            }
            for body in children {
                visit(body, found);
            }
        }
    }

    let mut found = Vec::new();
    for func in &sir.functions {
        visit(&func.body, &mut found);
    }
    for robot in &sir.robots {
        for behavior in &robot.behaviors {
            visit(&behavior.body, &mut found);
        }
    }
    found
}

#[cfg(feature = "llvm")]
use spanda_interpreter::RunResult;
#[cfg(feature = "llvm")]
use spanda_llvm::{compile_native, CompileNativeOptions};
#[cfg(feature = "llvm")]
use spanda_runtime::robot_state::{PoseState, RobotState, VelocityState};
#[cfg(feature = "llvm")]
use spanda_runtime::telemetry::RuntimeTelemetry;
#[cfg(feature = "llvm")]
use spanda_sir::{lower_program, sir_native_eligible};
#[cfg(feature = "llvm")]
use std::path::PathBuf;
#[cfg(feature = "llvm")]
use std::process::Command;

/// Outcome of attempting native execution before interpreter fallback.
#[cfg(feature = "llvm")]
#[allow(clippy::large_enum_variant)]
pub enum NativeRunAttempt {
    Executed(RunResult),
    Fallback { reason: String },
}

#[cfg(feature = "llvm")]
pub fn try_run_native(source: &str, options: &RunOptions) -> NativeRunAttempt {
    if !options.execution_runtime.prefers_native() {
        return NativeRunAttempt::Fallback {
            reason: "runtime mode prefers interpreter".into(),
        };
    }

    let unsupported = native_unsupported_options(options);
    if !unsupported.is_empty() {
        return NativeRunAttempt::Fallback {
            reason: format!(
                "native runtime does not support: {}",
                unsupported.join(", ")
            ),
        };
    }

    let program = match crate::compile::compile(source) {
        Ok(result) => result.program,
        Err(error) => {
            return NativeRunAttempt::Fallback {
                reason: format!("compile failed: {error}"),
            };
        }
    };

    let sir = lower_program(&program);
    if !sir_native_eligible(&sir) {
        return NativeRunAttempt::Fallback {
            reason: "program contains statements unsupported by native codegen".into(),
        };
    }

    let unsupported = native_unsupported_statements(&sir);
    if !unsupported.is_empty() {
        return NativeRunAttempt::Fallback {
            reason: format!(
                "run/sim semantics differ on native for: {}",
                unsupported.join(", ")
            ),
        };
    }

    let workspace = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // Per-run output so concurrent runs never overwrite or execute each other's binary.
    let run_dir = match per_run_dir() {
        Ok(dir) => dir,
        Err(error) => {
            return NativeRunAttempt::Fallback {
                reason: format!("native temp dir failed: {error}"),
            };
        }
    };
    let output = run_dir.path.join("spanda-program-run");
    let compile = compile_native(
        &sir,
        &CompileNativeOptions {
            output: output.clone(),
            clang: None,
            workspace_root: workspace,
            target_triple: None,
            hal_profile: None,
        },
    );

    let compile = match compile {
        Ok(result) => result,
        Err(error) => {
            return NativeRunAttempt::Fallback {
                reason: format!("native compile failed: {error}"),
            };
        }
    };

    let output = Command::new(&compile.executable)
        .output()
        .map_err(|error| error.to_string());

    let output = match output {
        Ok(output) => output,
        Err(error) => {
            return NativeRunAttempt::Fallback {
                reason: format!("native execute failed: {error}"),
            };
        }
    };

    if !output.status.success() && options.execution_runtime.allows_interpreter_fallback() {
        return NativeRunAttempt::Fallback {
            reason: format!(
                "native binary exited with status {}",
                output.status.code().unwrap_or(-1)
            ),
        };
    }

    let mut logs = Vec::new();
    if !output.stdout.is_empty() {
        logs.extend(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_string),
        );
    }
    if !output.stderr.is_empty() {
        logs.extend(
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .map(|line| format!("[native] {line}")),
        );
    }
    logs.insert(
        0,
        format!("runtime: native ({})", compile.executable.display()),
    );

    NativeRunAttempt::Executed(RunResult {
        state: RobotState {
            pose: PoseState {
                x: 0.0,
                y: 0.0,
                theta: 0.0,
                z: None,
            },
            velocity: VelocityState {
                linear: 0.0,
                angular: 0.0,
            },
            emergency_stop: false,
        },
        events: logs.clone(),
        logs,
        metrics: RuntimeTelemetry::default(),
        mission_trace: None,
        twin_replay: None,
    })
}

/// Unique per-run directory, removed on drop.
#[cfg(feature = "llvm")]
struct RunDir {
    path: PathBuf,
}

#[cfg(feature = "llvm")]
impl Drop for RunDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(feature = "llvm")]
fn per_run_dir() -> std::io::Result<RunDir> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "spanda-native-{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&path)?;
    Ok(RunDir { path })
}

#[cfg(feature = "llvm")]
pub fn warn_native_fallback(reason: &str) {
    if matches!(
        std::env::var("SPANDA_QUIET").ok().as_deref(),
        Some("1") | Some("true") | Some("yes") | Some("on")
    ) {
        return;
    }
    eprintln!("[spanda] native runtime unavailable ({reason}); falling back to interpreter LTS");
}

#[cfg(not(feature = "llvm"))]
pub enum NativeRunAttempt {
    Fallback { reason: String },
}

#[cfg(not(feature = "llvm"))]
pub fn try_run_native(_source: &str, _options: &RunOptions) -> NativeRunAttempt {
    NativeRunAttempt::Fallback {
        reason: "CLI built without llvm feature".into(),
    }
}

#[cfg(not(feature = "llvm"))]
pub fn warn_native_fallback(reason: &str) {
    let _ = reason;
}

#[cfg(test)]
mod tests {
    use super::native_unsupported_options;
    use spanda_interpreter::RunOptions;

    #[test]
    fn default_options_allow_native() {
        assert!(native_unsupported_options(&RunOptions::default()).is_empty());
    }

    #[test]
    fn enforcement_options_block_native() {
        let options = RunOptions {
            enforce_certify: true,
            enforce_policy: Some("strict".into()),
            trigger_kill_switch: Some("halt".into()),
            ..RunOptions::default()
        };
        let unsupported = native_unsupported_options(&options);
        for name in ["enforce_certify", "enforce_policy", "trigger_kill_switch"] {
            assert!(
                unsupported.contains(&name),
                "missing {name}: {unsupported:?}"
            );
        }
    }

    #[test]
    fn recording_and_export_options_block_native() {
        let options = RunOptions {
            record_trace: true,
            twin_export_path: Some("twin.json".into()),
            persist_telemetry: true,
            ..RunOptions::default()
        };
        let unsupported = native_unsupported_options(&options);
        for name in ["record_trace", "twin_export_path", "persist_telemetry"] {
            assert!(
                unsupported.contains(&name),
                "missing {name}: {unsupported:?}"
            );
        }
    }

    #[test]
    fn empty_module_registry_allows_native() {
        // The CLI always attaches a registry; an empty one must not disable native.
        let options = RunOptions {
            module_registry: Some(Default::default()),
            ..RunOptions::default()
        };
        assert!(native_unsupported_options(&options).is_empty());
    }

    #[test]
    fn populated_module_registry_blocks_native() {
        let module = crate::compile::compile("fn helper() -> int { return 1; }")
            .expect("module compiles")
            .program;
        let registry =
            spanda_typecheck::ModuleRegistry::from_programs(&[("lib.helpers".into(), module)]);
        let options = RunOptions {
            module_registry: Some(registry),
            ..RunOptions::default()
        };
        assert_eq!(
            native_unsupported_options(&options),
            vec!["module_registry"]
        );
    }

    fn statements_for(source: &str) -> Vec<&'static str> {
        let program = crate::compile::compile(source)
            .expect("test program compiles")
            .program;
        super::native_unsupported_statements(&spanda_sir::lower_program(&program))
    }

    #[test]
    fn straight_line_behavior_allows_native() {
        let source = r#"
robot Bot {
  actuator wheels: DifferentialDrive;
  behavior go() {
    wheels.stop();
  }
}
"#;
        assert!(statements_for(source).is_empty());
    }

    #[test]
    fn loop_and_publish_block_native() {
        let source = r#"
robot Bot {
  topic ping: String publish on "/ping";
  behavior tick() {
    loop every 200ms {
      publish ping with "hi";
    }
  }
}
"#;
        assert_eq!(statements_for(source), vec!["loop every", "publish"]);
    }
}
