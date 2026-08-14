use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// ==========================================================
// EMBED ONLY XDELTA AND PATCHES
// ==========================================================
static XDELTA_EXE_BYTES: &[u8] = include_bytes!("../assets/xdelta3.exe");
static XDELTA_PATCH_BYTES1: &[u8] = include_bytes!("../assets/data_win.xdelta");
static XDELTA_PATCH_BYTES2: &[u8] = include_bytes!("../assets/Slayblade_exec.xdelta");

fn main() {
    println!("=== Slayblades Mod Loader Installer ===");

    let current_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| env::current_dir().expect("Failed to get current directory"));

    let data_win_path = current_dir.join("data.win");

    if !data_win_path.exists() {
        println!("[!] ERROR: data.win not found! Please place Installer.exe in your game folder.");
        wait_for_exit();
        return;
    }

    match run_installation_pipeline(&current_dir) {
        Ok(_) => println!("\n[SUCCESS] SBMAPI Mod Loader installed successfully!"),
        Err(e) => println!("\n[!] INSTALLATION FAILED: {}", e),
    }

    wait_for_exit();
}

fn run_installation_pipeline(game_dir: &PathBuf) -> Result<(), String> {
    // Create temporary working folder inside the game folder (Guarantees same drive letter!)
    let temp_dir = game_dir.join(".sbmapi_temp");
    fs::create_dir_all(&temp_dir).map_err(|e| format!("Failed to create temp dir: {}", e))?;

    let xdelta_exe_path = temp_dir.join("xdelta3.exe");
    let patch_path1 = temp_dir.join("data_win.xdelta");
    let patch_path2 = temp_dir.join("Slayblade_exec.xdelta");

    println!("[Installer] Unpacking installer tools...");
    fs::write(&xdelta_exe_path, XDELTA_EXE_BYTES).map_err(|e| e.to_string())?;
    fs::write(&patch_path1, XDELTA_PATCH_BYTES1).map_err(|e| e.to_string())?;
    fs::write(&patch_path2, XDELTA_PATCH_BYTES2).map_err(|e| e.to_string())?;

    let data_win_path = game_dir.join("data.win");
    let exec_path = game_dir.join("Slayblade.exe");

    let data_win_temp = temp_dir.join("data_patched.win");
    let exec_temp = temp_dir.join("Slayblade_patched.exe");

    // STEP 1: Harvest hit1.ogg .. hit9.ogg directly from local audiogroup1.dat
    println!("[Installer] Step 1/3: Harvesting hit sound effects from audiogroup1.dat...");
    match harvest_hit_sounds_only(game_dir) {
        Ok(count) => println!("[Installer] Successfully harvested {} hit sound effects!", count),
        Err(e) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(format!("Hit sound extraction failed: {}", e));
        }
    }

    // STEP 2: Patch GML Code into data.win
    println!("[Installer] Step 2/3: Patching GML code into data.win...");
    let xdelta_data_status = Command::new(&xdelta_exe_path)
        .args([
            "-d", 
            "-f",
            "-s", data_win_path.to_str().unwrap(), 
            patch_path1.to_str().unwrap(), 
            data_win_temp.to_str().unwrap()
        ])
        .status()
        .map_err(|e| format!("Failed to run xdelta3: {}", e))?;

    if !xdelta_data_status.success() {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("data.win patching failed. Ensure data.win is clean and unmodded.".to_string());
    }

    let _ = fs::remove_file(&data_win_path);
    fs::rename(&data_win_temp, &data_win_path)
        .map_err(|e| format!("Failed to replace data.win: {}", e))?;

    // STEP 3: Patch Slayblade.exe (YYC -> VM Runner)
    println!("[Installer] Step 3/3: Patching Slayblade.exe...");
    let xdelta_exec_status = Command::new(&xdelta_exe_path)
        .args([
            "-d", 
            "-f",
            "-s", exec_path.to_str().unwrap(), 
            patch_path2.to_str().unwrap(), 
            exec_temp.to_str().unwrap()
        ])
        .status()
        .map_err(|e| format!("Failed to run xdelta3: {}", e))?;

    if !xdelta_exec_status.success() {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("Slayblade.exe patching failed. Ensure Slayblade.exe is clean and unmodded.".to_string());
    }

    let _ = fs::remove_file(&exec_path);
    fs::rename(&exec_temp, &exec_path)
        .map_err(|e| format!("Failed to replace Slayblade.exe: {}", e))?;

    // Clean up temp folder
    let _ = fs::remove_dir_all(&temp_dir);

    Ok(())
}

/// Parses audiogroup1.dat AUDO chunk and extracts ONLY hit1.ogg through hit9.ogg
fn harvest_hit_sounds_only(game_dir: &Path) -> Result<usize, String> {
    let audiogroup_path = game_dir.join("audiogroup1.dat");

    if !audiogroup_path.exists() {
        println!("[Installer] audiogroup1.dat not found, skipping hit sound extraction.");
        return Ok(0);
    }

    let bytes = fs::read(&audiogroup_path)
        .map_err(|e| format!("Failed to read audiogroup1.dat: {}", e))?;

    // Find "AUDO" chunk inside audiogroup1.dat
    let audo_pos = match bytes.windows(4).position(|w| w == b"AUDO") {
        Some(pos) => pos,
        None => return Err("AUDO chunk not found in audiogroup1.dat".to_string()),
    };

    if audo_pos + 12 > bytes.len() {
        return Err("Malformed AUDO chunk in audiogroup1.dat".to_string());
    }

    let count = u32::from_le_bytes(bytes[audo_pos + 8..audo_pos + 12].try_into().unwrap()) as usize;
    let ptrs_start = audo_pos + 12;

    let hit_names = ["hit1", "hit2", "hit3", "hit4", "hit5", "hit6", "hit7", "hit8", "hit9"];
    let mut extracted = 0;

    for i in 0..count.min(hit_names.len()) {
        let ptr_pos = ptrs_start + (i * 4);
        if ptr_pos + 4 > bytes.len() { break; }

        let audio_offset = u32::from_le_bytes(bytes[ptr_pos..ptr_pos + 4].try_into().unwrap()) as usize;

        if audio_offset + 4 <= bytes.len() {
            let data_length = u32::from_le_bytes(bytes[audio_offset..audio_offset + 4].try_into().unwrap()) as usize;
            let start = audio_offset + 4;
            let end = start + data_length;

            if end <= bytes.len() {
                let audio_bytes = &bytes[start..end];
                let filename = format!("{}.ogg", hit_names[i]);

                println!("[Installer] Extracting hit sound: {}", filename);

                // Save directly to root game folder where Slayblade.exe looks for hit4.ogg
                let root_file = game_dir.join(&filename);
                if fs::write(&root_file, audio_bytes).is_ok() {
                    extracted += 1;
                }
            }
        }
    }

    Ok(extracted)
}

fn wait_for_exit() {
    println!("\nPress Enter to exit...");
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}