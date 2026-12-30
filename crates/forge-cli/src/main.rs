mod commands;
mod tui;
use clap::Parser;
use commands::{
    app_data_dir, legacy_app_data_dir, migrate_legacy_data_dir, resolve_locale, run_command, Cli,
    Commands,
};
use forge_i18n::errors::localize_git_error;
use forge_i18n::I18n;

fn main() {
    let cli = Cli::parse();
    let data_dir = app_data_dir();

    migrate_legacy_data_dir(&data_dir, &legacy_app_data_dir());
    let i18n = I18n::new();
    let locale = resolve_locale(cli.lang.as_deref(), &data_dir);
    let result = match cli.command {
        None | Some(Commands::Tui) => tui::run(&cli.repo, &data_dir, locale),
        Some(cmd) => run_command(cmd, &cli.repo, &data_dir, &i18n, locale),
    };

    if let Err(e) = result {
        let localized = localize_git_error(&e, locale).localized;
        eprintln!("{}", i18n.t_with(locale, "cli.errorPrefix", &[("error", &localized)]));
        std::process::exit(1);
    }
}
