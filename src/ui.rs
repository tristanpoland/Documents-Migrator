use colored::*;

/// Print a success message (green).
pub fn success(msg: impl AsRef<str>) {
    println!("{} {}", "[✔]".green().bold(), msg.as_ref().green());
}

/// Print an info message (cyan).
pub fn info(msg: impl AsRef<str>) {
    println!("{} {}", " ∙".cyan(), msg.as_ref().cyan());
}

/// Print a warning message (yellow).
pub fn warn(msg: impl AsRef<str>) {
    println!("{} {}", "[!]".yellow().bold(), msg.as_ref().yellow());
}

/// Print an error message (red).
pub fn error(msg: impl AsRef<str>) {
    eprintln!("{} {}", "[✘]".red().bold(), msg.as_ref().red());
}

/// Print a step header (bright white / bold).
pub fn step(emoji: &str, msg: impl AsRef<str>) {
    println!("\n{} {}", emoji, msg.as_ref().bold());
}

/// Print a detail line (dimmed).
pub fn detail(msg: impl AsRef<str>) {
    println!("  {}", msg.as_ref().dimmed());
}

/// Print a section divider.
pub fn divider() {
    println!("{}", "─".repeat(60).dimmed());
}

/// Print the migration complete banner.
pub fn migration_complete(src: &std::path::Path, dst: &std::path::Path, junction: &std::path::Path) {
    println!();
    divider();
    println!(
        "{}  {}",
        "✓".green().bold(),
        "MIGRATION COMPLETE".green().bold()
    );
    divider();
    println!("  Source:      {}", src.display().to_string().dimmed());
    println!("  Destination: {}", dst.display().to_string().cyan());
    println!("  Junction:    {}  →  {}", junction.display().to_string().yellow(), dst.display().to_string().cyan());
    println!();
    info("All apps see files at the original path.");
    info("To undo: run with --uninstall.");
    divider();
}
