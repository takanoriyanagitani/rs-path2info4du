use std::io;
use std::process::ExitCode;

use rs_path2info4du::stdin2info2stdout_default;

fn sub() -> Result<(), io::Error> {
    stdin2info2stdout_default()
}

fn main() -> ExitCode {
    sub().map(|_| ExitCode::SUCCESS).unwrap_or_else(|e| {
        eprintln!("{e}");
        ExitCode::FAILURE
    })
}
