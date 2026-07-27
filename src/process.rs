use std::process::Command;
use std::time::Duration;

/// Kill common applications and services that may hold locks on Documents.
pub fn stop_lockers() {
    println!("Stopping services that may lock Documents...");
    for svc in &["WSearch", "StorSvc"] {
        let _ = Command::new("net")
            .args(&["stop", svc, "/y"])
            .output();
    }

    println!("\nNOTE: Save your work in any open applications!");
    println!("\nStopping common applications...");
    let common = [
        "WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE", "OUTLOOK.EXE", "ONENOTE.EXE",
        "OneDrive.exe", "OneDriveUpdater.exe", "Teams.exe",
        "chrome.exe", "firefox.exe", "msedge.exe",
        "Code.exe", "notepad++.exe", "sublime_text.exe", "slack.exe", "discord.exe",
    ];
    for app in &common {
        let _ = Command::new("taskkill")
            .args(&["/f", "/im", app])
            .output();
    }

    std::thread::sleep(Duration::from_secs(2));
}
