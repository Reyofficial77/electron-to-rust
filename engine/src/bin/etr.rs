use std::{env, path::Path, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 || !matches!(args[1].as_str(), "analyze" | "convert") {
        eprintln!("Usage: etr <analyze|convert> <project-directory>");
        return ExitCode::FAILURE;
    }
    let path = Path::new(&args[2]);
    let result = if args[1] == "analyze" {
        etr_engine::analyze(path).map(|r| format!("{r:#?}"))
    } else {
        etr_engine::convert(path, |m| eprintln!("{m}")).map(|p| p.display().to_string())
    };
    match result {
        Ok(message) => { println!("{message}"); ExitCode::SUCCESS }
        Err(error) => { eprintln!("{error}"); ExitCode::FAILURE }
    }
}
