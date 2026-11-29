use std::process::ExitCode;

use mcp_repo_mind::cli::{self, Command, ProcessEnv};

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());
    match cli::parse(args, &ProcessEnv) {
        Ok(Command::Help) => {
            print!("{}", cli::HELP);
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("mcp-repo-mind {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Serve(config)) => match mcp_repo_mind::run(config) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("mcp-repo-mind: {error}");
                ExitCode::FAILURE
            }
        },
        Ok(Command::Gain(options)) => match mcp_repo_mind::savings::gain(&options) {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("mcp-repo-mind: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("mcp-repo-mind: {error}");
            ExitCode::from(2)
        }
    }
}
