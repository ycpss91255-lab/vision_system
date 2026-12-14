use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use e2e_image_publisher::rclrs::{Context, CreateBasicExecutor};
use e2e_image_publisher::{cli, run};

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("e2e_image_publisher: {e}");
            return ExitCode::from(2);
        }
    };
    let result = Context::default_from_env()
        .map_err(|e| e.to_string())
        .and_then(|context| {
            let executor = context.create_basic_executor();
            let node = executor
                .create_node("e2e_image_publisher")
                .map_err(|e| e.to_string())?;
            run(&node, &args, &AtomicBool::new(false)).map_err(|e| e.to_string())
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("e2e_image_publisher: {e}");
            ExitCode::from(1)
        }
    }
}
