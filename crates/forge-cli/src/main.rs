mod commands;
mod tui;
use clap::Parser;
use commands::{app_data_dir, legacy_app_data_dir, migrate_legacy_data_dir, run_command, Cli, Commands};

fn main() {
    let cli = Cli::parse();
    let data_dir = app_data_dir();

    migrate_legacy_data_dir(&data_dir, &legacy_app_data_dir());
    let result = match cli.command {
        None | Some(Commands::Tui) => tui::run(&cli.repo, &data_dir),
        Some(cmd) => run_command(cmd, &cli.repo, &data_dir),
    };

    if let Err(e) = result {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
