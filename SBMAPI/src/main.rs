use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

const DEFAULT_APP_ID: &str = "4117730";

fn main() {
    // Check if --verbose flag was passed to sbmapi
    let args: Vec<String> = env::args().collect();
    let is_verbose = args.iter().any(|arg| arg == "--verbose");

    if is_verbose {
        println!("Slayblades Modded Launcher (Verbose Mode)");
    } else {
        println!("Slayblades Modded Launcher");
    }

    // Determine launcher directory
    let launcher_dir = match env::current_exe() {
        Ok(exe_path) => exe_path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        Err(_) => Path::new(".").to_path_buf(),
    };

    let game_exe_path = launcher_dir.join("Slayblade.exe");

    if !game_exe_path.exists() {
        println!("[!] ERROR: Slayblade.exe not found at {:?}", game_exe_path);
        if is_verbose {
            wait_for_exit();
        }
        return;
    }

    // --- STEAM RESTART FIX: Handle steam_appid.txt & Read-Only lock ---
    let appid_path = launcher_dir.join("steam_appid.txt");
    let app_id = if appid_path.exists() {
        fs::read_to_string(&appid_path)
            .unwrap_or_else(|_| DEFAULT_APP_ID.to_string())
            .trim()
            .to_string()
    } else {
        // Write the file if missing
        let _ = fs::write(&appid_path, DEFAULT_APP_ID);
        DEFAULT_APP_ID.to_string()
    };

    // Lock the file as Read-Only so Steamworks SDK cannot delete it
    if let Ok(metadata) = fs::metadata(&appid_path) {
        let mut permissions = metadata.permissions();
        permissions.set_readonly(true);
        let _ = fs::set_permissions(&appid_path, permissions);
    }

    // Prepare game command
    let mut command = Command::new(&game_exe_path);

    // --- STEAM RESTART FIX: Inject App ID into process memory ---
    command.env("SteamAppId", &app_id);
    command.env("SteamGameId", &app_id);

    command.arg("--modded");

    if is_verbose {
        command.arg("--verbose");
    }

    command
        .current_dir(&launcher_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            println!("[!] ERROR: Could not start game process: {}", e);
            if is_verbose {
                wait_for_exit();
            }
            return;
        }
    };

    if is_verbose {
        println!(
            "[Launcher] Process started (PID: {} | AppID: {}). Hooking logs...\n",
            child.id(),
            app_id
        );
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // Reader thread for standard output
    let stdout_thread = thread::spawn(move || {
        if let Some(out) = stdout {
            let reader = BufReader::new(out);
            for line in reader.lines().map_while(Result::ok) {
                // In verbose mode, show everything.
                // In normal mode, show only mod logs and errors.
                if is_verbose || is_mod_or_error_log(&line) {
                    println!("{}", line);
                }
            }
        }
    });

    // Reader thread for standard error
    let stderr_thread = thread::spawn(move || {
        if let Some(err) = stderr {
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                // Always display stderr messages as errors
                eprintln!("[GML Error] {}", line);
            }
        }
    });

    // Wait for the game process to exit
    let _ = child.wait();

    // Drain log threads
    let _ = stdout_thread.join();
    let _ = stderr_thread.join();

    // Only stay open after closing if in verbose mode
    if is_verbose {
        println!("\n[Launcher] Game process ended.");
        wait_for_exit();
    }
}

/// Filter function to determine if a log line is from a mod or an error
fn is_mod_or_error_log(line: &str) -> bool {
    // Hide verbose engine initialization messages in normal mode
    if line.contains("[SBMAPI-Verbose]") {
        return false;
    }

    let lower = line.to_lowercase();

    // Match mod tags or error keywords
    line.contains("[Lua]")
        || line.contains("[LuaJIT]")
        || line.contains("[Lua Error]")
        || line.contains("[SBMAPI]")
        || line.contains("[GML]")
        || lower.contains("error")
        || lower.contains("warning")
        || lower.contains("exception")
}

fn wait_for_exit() {
    println!("Press Enter to exit...");
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}