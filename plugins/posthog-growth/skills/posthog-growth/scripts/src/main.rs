use std::process::ExitCode;

fn main() -> ExitCode {
    match posthog_growth_doctor::run_cli(std::env::args().skip(1)) {
        Ok(outcome) => {
            println!("{}", outcome.output);
            ExitCode::from(outcome.exit_code)
        }
        Err(error) => {
            eprintln!("posthog-growth-doctor: {error}");
            ExitCode::from(1)
        }
    }
}
