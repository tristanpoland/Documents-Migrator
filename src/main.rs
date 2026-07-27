// ── Platform gate ───────────────────────────────────────────────
#[cfg(not(windows))]
compile_error!("documents-migrator only works on Windows (requires Win32 APIs for junctions and registry).");

mod admin;
mod config;
mod drive;
mod io;
mod junction;
mod process;
mod registry;
mod state;
mod ui;
mod win32;

use clap::Parser;
use colored::*;
use std::path::Path;
use state::dir_size;

/// Migrate your Windows Documents folder to another drive with a junction
/// so all applications continue to see files at the original path.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[arg(long)]
    uninstall: bool,

    #[arg(long)]
    skip_copy: bool,

    #[arg(long)]
    no_kill: bool,

    #[arg(short = 'y', long)]
    yes: bool,

    /// Simulate the migration without making any changes (timed no-op).
    #[arg(long)]
    dry_run: bool,
}

/// Helper: if `--dry-run` is active, print a label with a delay instead of executing.
macro_rules! dry {
    ($args:expr, $label:expr, || $body:block) => {
        if $args.dry_run {
            let dur = std::time::Duration::from_millis(400);
            print!("  {} ", $label.dimmed());
            let _ = std::io::Write::flush(&mut std::io::stdout());
            std::thread::sleep(dur);
            println!("{}", "[DRY-RUN \u{2014} skipped]".yellow().dimmed());
        } else {
            $body
        }
    };
}

fn main() {
    // Enable ANSI color support on Windows consoles
    #[cfg(windows)]
    let _ = colored::control::set_virtual_terminal(true);

    let args = Args::parse();

    if !admin::is_admin() {
        ui::warn("Administrator privileges required — restarting with UAC...");
        let exe = std::env::current_exe().unwrap_or_default();
        let cmd_args: Vec<String> = std::env::args().skip(1).collect();
        admin::runas(&exe, &cmd_args);
        return;
    }

    let script_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let cfg_path = config::Config::path(&script_dir);

    let userprofile = std::env::var("USERPROFILE").unwrap_or_default();
    let default_docs = Path::new(&userprofile).join("Documents");

    let reg_val = registry::read_shell_folder();
    let mut docs_path = default_docs.clone();

    if let Some(cfg) = config::Config::load(&cfg_path) {
        let op = Path::new(&cfg.original_path);
        let op_str = op.to_string_lossy();
        if op.exists() && !drive::is_drive_root(&op_str) {
            docs_path = op.to_path_buf();
        }
    }

    ui::step("📁", format!("Documents folder: {}", docs_path.display()));

    // ── UNINSTALL ────────────────────────────────────────────────
    if args.uninstall {
        ui::step("↩", "Undoing migration".to_string());
        if !cfg_path.exists() {
            ui::error("No migration config found. Nothing to undo.");
            io::wait_for_enter("\nPress Enter to exit");
            return;
        }
        let cfg = match config::Config::load(&cfg_path) {
            Some(c) => c,
            None => { ui::error("Failed to load config."); io::wait_for_enter("\nPress Enter to exit"); return; }
        };

        dry!(&args, "remove junction", || {
            if junction::is_junction(&docs_path) {
                if let Some(t) = junction::junction_target(&docs_path) {
                    ui::info(format!("Removing junction {} → {}", docs_path.display(), t));
                }
                junction::remove_junction(&docs_path);
            } else {
                ui::info("No junction found.");
            }
        });

        let backup_str = format!("{}.backup", docs_path.to_string_lossy());
        let backup = Path::new(&backup_str);
        dry!(&args, "restore backup", || {
            if backup.exists() {
                ui::info(format!("Restoring from backup: {}", backup.display()));
                if docs_path.exists() { let _ = std::fs::remove_dir_all(&docs_path); }
                let _ = std::fs::rename(backup, &docs_path);
            }
        });

        dry!(&args, "copy back", || {
            if !backup.exists() {
                let dest = Path::new(&cfg.destination);
                if dest.exists() && dir_size(dest) > 0 {
                    ui::info(format!("Copying files back from {}...", cfg.destination));
                    run_robocopy(dest, &docs_path);
                }
            }
        });

        dry!(&args, "restore registry", || {
            if let Some(ref val) = cfg.reg_personal_user {
                registry::write_shell_folder(val);
            }
        });

        if !args.dry_run { let _ = std::fs::remove_file(&cfg_path); }
        ui::success("Migration fully undone.");
        io::wait_for_enter("\nPress Enter to exit");
        return;
    }

    // ── MIGRATE ──────────────────────────────────────────────────
    ui::warn("This will migrate your Documents folder to another drive.");
    ui::warn("All applications using Documents will be forcefully closed.");
    ui::info("A junction will be created so apps still see files at the original path.");
    ui::info("This is undoable by running with --uninstall.\n");

    if !args.yes {
        let confirm = io::read_line("Type 'YES' to continue: ");
        if confirm != "YES" { ui::info("Aborted."); io::wait_for_enter("\nPress Enter to exit"); return; }
    } else {
        ui::detail("--yes passed, skipping confirmation.");
    }

    let drives = drive::list_fixed_drives();
    let selected = match drive::select_drive(&drives) {
        Some(d) => d,
        None => { io::wait_for_enter("\nPress Enter to exit"); return; }
    };
    let dest_root = selected.root.trim_end_matches('\\').to_string();
    ui::success(format!("Selected {} — {} GB free",
        format!("{}\\", dest_root).bold(), selected.free_bytes / (1024 * 1024 * 1024)));

    let dest_path = if selected.item_count == 0 {
        Path::new(&dest_root).to_path_buf()
    } else {
        Path::new(&dest_root).join("Documents")
    };
    ui::detail(format!("Destination: {}", dest_path.display()));

    let docs_upper = docs_path.to_string_lossy().trim_end_matches('\\').to_uppercase();
    let dest_upper = dest_path.to_string_lossy().trim_end_matches('\\').to_uppercase();
    if docs_upper == dest_upper {
        ui::error("Source and destination are the same path. Nothing to migrate.");
        io::wait_for_enter("\nPress Enter to exit");
        return;
    }

    let orig_save = if drive::is_drive_root(&docs_path.to_string_lossy()) {
        default_docs.to_string_lossy().to_string()
    } else {
        docs_path.to_string_lossy().to_string()
    };
    let cfg = config::Config::new(Path::new(&orig_save), &dest_path,
        reg_val.clone(), registry::read_shell_folder_legacy());
    cfg.save(&cfg_path);
    ui::detail(format!("Config saved to {}", cfg_path.display()));

    // ── State detection (read-only) ──────────────────────────────
    ui::step("🔍", "Analyzing current state".to_string());
    let mut st = state::SystemState::detect(&docs_path, &dest_path, &dest_root);

    // ── Auto-redirect check (no mutations) ───────────────────────
    let mut final_dest = dest_path.clone();
    if st.dest_bytes == 0 && st.src_bytes > 0 {
        let root_path = Path::new(&dest_root);
        let root_names = drive::top_level_names(root_path);
        let src_names = st.real_source.as_ref()
            .map(|p| drive::top_level_names(p))
            .unwrap_or_default();
        let matched = src_names.iter().filter(|n| root_names.contains(n)).count();
        if !src_names.is_empty() && matched > 0 {
            ui::detail(format!("Found {} of {} source items at {} root — files are there.", matched, src_names.len(), dest_root));
            final_dest = root_path.to_path_buf();
        }
    }

    // ── Junction fix (only if dest changed from what junction points to) ─
    let mut docs_is_junction = st.docs_is_junction;
    if docs_is_junction {
        if let Some(ref target) = st.junction_target {
            let trimmed = target.trim();
            let desired_str = final_dest.to_string_lossy().to_string();
            let desired = desired_str.trim_end_matches('\\');
            if trimmed != desired {
                ui::detail(format!("Junction points to '{}' but should point to '{}'.", trimmed, desired));
                dry!(&args, "remove old junction", || {
                    junction::remove_junction(&docs_path);
                });
                docs_is_junction = false; // will be re-created in step 3
            } else {
                ui::detail(format!("Junction already points to correct target ({}).", desired));
                final_dest = Path::new(desired).to_path_buf(); // sync
            }
        }
    }

    // Sync st.dest_path with final decision so rest of code uses it
    st.dest_path = final_dest;

    // ── Recalculate needs after possible junction fix ─────────────
    let dest_bytes = if st.dest_path.exists() { state::dir_size(&st.dest_path) } else { 0 };
    let needs_copy = if args.skip_copy {
        false
    } else {
        dest_bytes == 0 || (st.src_bytes > 0 && dest_bytes != st.src_bytes)
    };
    let needs_rename = !docs_is_junction && docs_path.exists() && !st.backup_exists;
    let needs_junction = !docs_is_junction;

    ui::detail(format!("docs is junction: {}", docs_is_junction));
    ui::detail(format!("backup exists:    {} (is junction: {})", st.backup_exists, st.backup_is_junction));
    ui::detail(format!("source bytes:     {}", st.src_bytes));
    ui::detail(format!("dest bytes:       {}", dest_bytes));
    ui::detail(format!("needs copy:       {}", needs_copy));
    ui::detail(format!("needs rename:     {}", needs_rename));
    ui::detail(format!("needs junction:   {}", needs_junction));

    // ── Step 1: Copy ─────────────────────────────────────────────
    if needs_copy {
        ui::step("📋", "Copying files".to_string());
        dry!(&args, "stop lockers + copy", || {
            if !args.no_kill { process::stop_lockers(); }
            else { ui::detail("-NoKill set, skipping process termination."); }
            if !st.dest_path.exists() { let _ = std::fs::create_dir_all(&st.dest_path); }
            if let Some(ref src) = st.real_source {
                ui::info(format!("Copying {} → {}", src.display(), st.dest_path.display()));
                run_robocopy(src, &st.dest_path);
                ui::success("Copy complete.");
                ui::info("Verifying copy integrity...");
                let src_b = dir_size(src);
                let dst_b = dir_size(&st.dest_path);
                if src_b != dst_b {
                    ui::error(format!("Byte mismatch! Source: {}, Destination: {}. Aborting.", src_b, dst_b));
                    io::wait_for_enter("\nPress Enter to exit");
                    std::process::exit(1);
                }
                ui::success(format!("Verified: {} bytes.", src_b));
            }
        });
    } else {
        ui::detail("Copy step skipped.");
    }

    // ── Step 2: Rename ───────────────────────────────────────────
    if needs_rename {
        ui::step("✂️", "Renaming Documents → Documents.backup".to_string());
        dry!(&args, "rename docs to backup", || {
            if !needs_copy && !args.no_kill { process::stop_lockers(); }
            match std::fs::rename(&st.docs_path, &st.backup_path) {
                Ok(_) => ui::success(format!("Renamed to {}", st.backup_path.display())),
                Err(e) => {
                    ui::error(format!("Failed to rename: {}", e));
                    if args.no_kill {
                        let ans = io::read_line("  (R)etry with kill, (S)chedule reboot, (A)bort: ");
                        if ans == "R" || ans == "r" {
                            process::stop_lockers();
                            if std::fs::rename(&st.docs_path, &st.backup_path).is_ok() {
                                ui::success(format!("Renamed to {}", st.backup_path.display()));
                            } else { ui::error("Still failed."); std::process::exit(1); }
                        } else if ans == "S" || ans == "s" {
                            junction::schedule_rename(&st.docs_path, &st.backup_path);
                            ui::info("Rename scheduled for next reboot.");
                            io::wait_for_enter("\nPress Enter to exit");
                            std::process::exit(0);
                        } else { std::process::exit(1); }
                    } else {
                        let ans = io::read_line("  (R)etry with kill, (A)bort: ");
                        if ans == "R" || ans == "r" {
                            process::stop_lockers();
                            if std::fs::rename(&st.docs_path, &st.backup_path).is_ok() {
                                ui::success(format!("Renamed to {}", st.backup_path.display()));
                            } else { ui::error("Still failed."); std::process::exit(1); }
                        } else { std::process::exit(1); }
                    }
                }
            }
        });
    } else if st.backup_exists {
        ui::detail(format!("Backup already exists at {} — skipping rename.", st.backup_path.display()));
    } else if st.docs_is_junction {
        ui::detail("Documents is already a junction — no rename needed.");
    }

    // ── Step 3: Junction ─────────────────────────────────────────
    if needs_junction {
        ui::step("🔗", "Creating junction".to_string());
        let src_norm = st.docs_path.to_string_lossy().trim_end_matches('\\').to_uppercase();
        let dst_norm = st.dest_path.to_string_lossy().trim_end_matches('\\').to_uppercase();
        if src_norm == dst_norm {
            ui::error("Source and destination are the same.");
            io::wait_for_enter("\nPress Enter to exit");
            return;
        }

        dry!(&args, "create junction", || {
            if st.docs_path.exists() && !junction::is_junction(&st.docs_path) {
                ui::warn("Documents exists as a normal folder.");
                let ans = io::read_line("Move to backup and create junction? (Y/N): ");
                if ans == "Y" || ans == "y" {
                    if st.backup_path.exists() { let _ = std::fs::remove_dir_all(&st.backup_path); }
                    let _ = std::fs::rename(&st.docs_path, &st.backup_path);
                } else { ui::info("Aborted."); std::process::exit(1); }
            }
            if !st.dest_path.exists() {
                ui::detail(format!("Creating target directory: {}", st.dest_path.display()));
                let _ = std::fs::create_dir_all(&st.dest_path);
            }
            ui::info(format!("{}  →  {}", st.docs_path.display().to_string().yellow(), st.dest_path.display()));
            junction::create_junction(&st.docs_path, &st.dest_path);
            if !st.docs_path.exists() || !junction::is_junction(&st.docs_path) {
                ui::error("Failed to create junction. Target must be on a local NTFS volume.");
                io::wait_for_enter("\nPress Enter to exit");
                std::process::exit(1);
            }
            ui::success("Junction created.");
        });
    } else {
        ui::detail("Junction already in place — skipping.");
    }

    // ── Step 4: Registry ─────────────────────────────────────────
    ui::step("📝", "Updating registry".to_string());
    dry!(&args, "write registry", || {
        registry::write_shell_folder(&st.dest_path.to_string_lossy());
        ui::success("Registry updated.");
    });
    ui::info("Changes take effect immediately for new processes.");
    ui::warn("Restart Explorer or log off/on for file dialogs to pick up the new path.");

    ui::migration_complete(&st.backup_path, &st.dest_path, &st.docs_path);
    io::wait_for_enter("\nPress Enter to exit");
}

fn run_robocopy(src: &Path, dst: &Path) {
    let _ = std::process::Command::new("robocopy")
        .args(&[src.to_str().unwrap_or(""), dst.to_str().unwrap_or(""),
            "/E", "/COPYALL", "/DCOPY:T", "/XJ", "/R:3", "/W:5", "/NP", "/NDL"])
        .status();
}


