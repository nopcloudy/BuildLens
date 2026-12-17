mod cli;
mod config;
mod event;
mod formatter;
mod manage;
mod parser;
mod runner;
#[cfg(test)]
mod tests;

fn main() {
    let code = cli::main().unwrap_or_else(|e| {
        eprintln!("buildlens: {e}");
        2
    });
    std::process::exit(code);
}
