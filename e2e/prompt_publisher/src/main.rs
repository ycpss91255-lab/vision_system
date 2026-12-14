use std::process::ExitCode;

use prompt_publisher::rclrs::{Context, CreateBasicExecutor};
use prompt_publisher::{cli, load, publish_all, PublishError};

fn block_termination_signals() -> libc::sigset_t {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    }
}

fn wait_for(set: &libc::sigset_t) {
    let mut signal = 0;
    unsafe {
        libc::sigwait(set, &mut signal);
    }
}

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("prompt_publisher: {e}");
            return ExitCode::from(2);
        }
    };
    let prompts = match load(&args.config) {
        Ok(prompts) => prompts,
        Err(e) => {
            eprintln!("prompt_publisher: {e}");
            return ExitCode::from(2);
        }
    };

    let signals = block_termination_signals();

    let published = Context::default_from_env()
        .map_err(PublishError::from)
        .and_then(|context| {
            let executor = context.create_basic_executor();
            let node = executor.create_node("prompt_publisher")?;
            let publishers = publish_all(&node, prompts)?;
            Ok((executor, node, publishers))
        });
    let _alive = match published {
        Ok(alive) => alive,
        Err(e) => {
            eprintln!("prompt_publisher: {e}");
            return ExitCode::from(1);
        }
    };

    wait_for(&signals);
    ExitCode::SUCCESS
}
