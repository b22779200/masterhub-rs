fn main() -> std::process::ExitCode {
    match hub_probe::run(std::env::args().skip(1), &mut std::io::stdout().lock()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            // Only static messages cross the CLI boundary, never OS/argument text.
            eprintln!("hub-probe: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}
