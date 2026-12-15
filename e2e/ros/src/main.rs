use std::process::ExitCode;

use e2e_check::e2e_core::{check_with_report, Collected, Expected, OutputKind};
use e2e_check::rclrs::{Context, CreateBasicExecutor};
use e2e_check::{cli, run_and_collect};

fn report_absent(expected: &Expected, requested: &[OutputKind]) {
    let nothing = Collected {
        request_id: "none".to_string(),
        mask_comparison: None,
        object_geometry: None,
        object_pose: None,
        pose_comparison: None,
        mark_offset: None,
    };
    check_with_report(&nothing, expected, requested, |row| println!("{row}"));
}

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("e2e_check: {e}");
            return ExitCode::from(2);
        }
    };
    let expected = match std::fs::read_to_string(&args.expected)
        .map_err(|e| format!("{}: {e}", args.expected.display()))
        .and_then(|text| Expected::parse(&text).map_err(|e| e.to_string()))
    {
        Ok(expected) => expected,
        Err(e) => {
            eprintln!("e2e_check: {e}");
            return ExitCode::from(2);
        }
    };

    let collected = Context::default_from_env()
        .map_err(|e| e.to_string())
        .and_then(|context| {
            let mut executor = context.create_basic_executor();
            let node = executor
                .create_node("e2e_check")
                .map_err(|e| e.to_string())?;
            run_and_collect(&mut executor, &node, &args.topics, &args.run, args.timeout)
                .map_err(|e| e.to_string())
        });
    let collected = match collected {
        Ok(c) => c,
        Err(e) => {
            eprintln!("e2e_check: {e}");
            report_absent(&expected, &args.topics.kinds());
            return ExitCode::from(1);
        }
    };

    let violations = check_with_report(&collected, &expected, &args.topics.kinds(), |row| {
        println!("{row}")
    });
    if violations.is_empty() {
        println!("e2e_check: request {:?} passed", collected.request_id);
        return ExitCode::SUCCESS;
    }
    for v in &violations {
        println!("{v}");
    }
    eprintln!(
        "e2e_check: request {:?}: {} violation(s)",
        collected.request_id,
        violations.len()
    );
    ExitCode::from(1)
}
