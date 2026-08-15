use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// ==========================================================
// EMBED ONLY XDELTA AND PATCHES (0 MB AUDIO IN DOWNLOAD!)
// ==========================================================
static XDELTA_EXE_BYTES: &[u8] = include_bytes!("../assets/xdelta3.exe");
static XDELTA_PATCH_BYTES1: &[u8] = include_bytes!("../assets/data_win.xdelta");
static XDELTA_PATCH_BYTES2: &[u8] = include_bytes!("../assets/Slayblade_exec.xdelta");

fn main() {
    println!("========================================");
    println!("   Slayblades Mod Loader Installer      ");
    println!("========================================\n");

    let current_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| env::current_dir().expect("Failed to get current directory"));

    let data_win_path = current_dir.join("data.win");
    let exec_path = current_dir.join("Slayblade.exe");

    if !data_win_path.exists() || !exec_path.exists() {
        println!("[!] ERROR: Game files not found!");
        println!("    Please ensure Installer.exe is placed directly in the Slayblade game folder.");
        wait_for_exit();
        return;
    }

    match run_installation_pipeline(&current_dir) {
        Ok(_) => {
            println!("\n[SUCCESS] SBMAPI Mod Loader installed successfully!");
            println!("          All audio harvested, hit sounds copied to root, and game patched.");
        }
        Err(e) => println!("\n[!] INSTALLATION FAILED: {}", e),
    }

    wait_for_exit();
}

fn run_installation_pipeline(game_dir: &PathBuf) -> Result<(), String> {
    let temp_dir = game_dir.join(".sbmapi_temp");
    fs::create_dir_all(&temp_dir).map_err(|e| format!("Failed to create temp dir: {}", e))?;

    let xdelta_exe_path = temp_dir.join("xdelta3.exe");
    let patch_path1 = temp_dir.join("data_win.xdelta");
    let patch_path2 = temp_dir.join("Slayblade_exec.xdelta");

    println!("[Installer] Unpacking temporary installer tools...");
    fs::write(&xdelta_exe_path, XDELTA_EXE_BYTES).map_err(|e| e.to_string())?;
    fs::write(&patch_path1, XDELTA_PATCH_BYTES1).map_err(|e| e.to_string())?;
    fs::write(&patch_path2, XDELTA_PATCH_BYTES2).map_err(|e| e.to_string())?;

    let data_win_path = game_dir.join("data.win");
    let exec_path = game_dir.join("Slayblade.exe");
    let music_dir = game_dir.join("music");

    let data_win_temp = temp_dir.join("data_patched.win");
    let exec_temp = temp_dir.join("Slayblade_patched.exe");

    // ------------------------------------------------------
    // STEP 1: Harvest all audio dynamically to music/
    // ------------------------------------------------------
    println!("\n[Installer] Step 1/4: Harvesting game audio into music/ folder...");
    match harvest_all_audio_to_music(game_dir, &music_dir) {
        Ok(count) => println!("[Installer] Successfully harvested {} total audio tracks!", count),
        Err(e) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(format!("Audio extraction failed: {}", e));
        }
    }

    // ------------------------------------------------------
    // STEP 2: Copy hit1..hit9 to Game Root (Side-by-side with .exe)
    // ------------------------------------------------------
    println!("\n[Installer] Step 2/4: Copying hit sound effects to game root...");
    copy_hit_sounds_to_root(&music_dir, game_dir);

    // ------------------------------------------------------
    // STEP 3: Patch GML Code into data.win
    // ------------------------------------------------------
    println!("\n[Installer] Step 3/4: Patching GML bytecode into data.win...");
    let xdelta_data_status = Command::new(&xdelta_exe_path)
        .args([
            "-d", 
            "-f",
            "-s", data_win_path.to_str().unwrap(), 
            patch_path1.to_str().unwrap(), 
            data_win_temp.to_str().unwrap()
        ])
        .status()
        .map_err(|e| format!("Failed to execute xdelta3 on data.win: {}", e))?;

    if !xdelta_data_status.success() {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("data.win patching failed. Ensure data.win is clean and unmodded.".to_string());
    }

    safe_replace_file(&data_win_temp, &data_win_path)?;

    // ------------------------------------------------------
    // STEP 4: Patch Slayblade.exe (YYC -> VM Runner Hook)
    // ------------------------------------------------------
    println!("\n[Installer] Step 4/4: Patching Slayblade.exe runner...");
    let xdelta_exec_status = Command::new(&xdelta_exe_path)
        .args([
            "-d", 
            "-f",
            "-s", exec_path.to_str().unwrap(), 
            patch_path2.to_str().unwrap(), 
            exec_temp.to_str().unwrap()
        ])
        .status()
        .map_err(|e| format!("Failed to execute xdelta3 on Slayblade.exe: {}", e))?;

    if !xdelta_exec_status.success() {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("Slayblade.exe patching failed. Ensure Slayblade.exe is clean and unmodded.".to_string());
    }

    safe_replace_file(&exec_temp, &exec_path)?;

    // Clean up temporary workspace
    let _ = fs::remove_dir_all(&temp_dir);

    Ok(())
}

/// Copies hit1.ogg..hit9.ogg (and .wav) from music/ into the game root
fn copy_hit_sounds_to_root(music_dir: &Path, game_dir: &Path) {
    let hit_prefixes = ["hit", "sndHit", "snd_hit", "Hit"];
    let extensions = ["ogg", "wav"];
    let mut copied_count = 0;

    for i in 1..=9 {
        for ext in &extensions {
            let target_filename = format!("hit{}.{}", i, ext);
            let dst = game_dir.join(&target_filename);

            // Check possible source names in music/ folder
            for prefix in &hit_prefixes {
                let src_filename = format!("{}{}.{}", prefix, i, ext);
                let src = music_dir.join(&src_filename);

                if src.exists() {
                    if fs::copy(&src, &dst).is_ok() {
                        println!("[Installer] Copied music/{} -> {}", src_filename, target_filename);
                        copied_count += 1;
                        break;
                    }
                }
            }
        }
    }

    println!("[Installer] Copied {} hit sound files to game root.", copied_count);
}

/// Safely replaces a target file, handling Windows handle locks and backup rollbacks
fn safe_replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    let backup = dst.with_extension("bak_installer");
    let _ = fs::remove_file(&backup);

    if dst.exists() {
        let _ = fs::rename(dst, &backup);
    }

    if let Err(e) = fs::rename(src, dst) {
        // Fallback: Copy if rename across drives/locks fails
        if let Err(copy_err) = fs::copy(src, dst) {
            let _ = fs::rename(&backup, dst); // Rollback
            return Err(format!("Failed to replace {}: {} (Copy error: {})", dst.display(), e, copy_err));
        }
        let _ = fs::remove_file(src);
    }

    let _ = fs::remove_file(&backup);
    Ok(())
}

/// Header Sanitizer: Detects OGG or WAV stream and trims to exact payload bounds
fn sanitize_audio_payload(raw_bytes: &[u8]) -> Option<(&[u8], &'static str)> {
    // Check for OggS container
    if let Some(ogg_start) = raw_bytes.windows(4).position(|w| w == b"OggS") {
        return Some((&raw_bytes[ogg_start..], "ogg"));
    }
    
    // Check for RIFF WAV container
    if let Some(wav_start) = raw_bytes.windows(4).position(|w| w == b"RIFF") {
        let wav_slice = &raw_bytes[wav_start..];
        if wav_slice.len() >= 8 {
            let chunk_size = u32::from_le_bytes(wav_slice[4..8].try_into().unwrap()) as usize;
            let full_wav_len = (chunk_size + 8).min(wav_slice.len());
            return Some((&wav_slice[..full_wav_len], "wav"));
        }
        return Some((wav_slice, "wav"));
    }

    None
}

/// Master Audio Harvester: Parses SOND manifest and extracts Group 0, Group 1, and loose files
fn harvest_all_audio_to_music(game_dir: &Path, music_dir: &Path) -> Result<usize, String> {
    let data_win_path = game_dir.join("data.win");
    let audiogroup_path = game_dir.join("audiogroup1.dat");

    fs::create_dir_all(music_dir).map_err(|e| format!("Failed to create music dir: {}", e))?;

    let mut total_extracted = 0;

    // 1. Build unified (GroupID, AudioID) -> SoundName map from data.win SOND chunk
    let sond_map = if data_win_path.exists() {
        parse_sond_manifest(&data_win_path).unwrap_or_default()
    } else {
        HashMap::new()
    };

    // 2. Extract embedded audio from data.win (Group 0)
    if data_win_path.exists() {
        if let Ok(count) = extract_audo_chunk(&data_win_path, 0, &sond_map, music_dir) {
            total_extracted += count;
        }
    }

    // 3. Extract embedded audio from audiogroup1.dat (Group 1)
    if audiogroup_path.exists() {
        if let Ok(count) = extract_audo_chunk(&audiogroup_path, 1, &sond_map, music_dir) {
            total_extracted += count;
        }
    }

    // 4. Move any loose .ogg or .wav files sitting in the root folder into music/
    if let Ok(entries) = fs::read_dir(game_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if ext_lower == "ogg" || ext_lower == "wav" {
                        if let Some(filename) = path.file_name() {
                            let dest = music_dir.join(filename);
                            if !dest.exists() {
                                if fs::copy(&path, &dest).is_ok() {
                                    println!("[Installer] Copied loose audio to music/{:?}", filename);
                                    total_extracted += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(total_extracted)
}

/// Parses the SOND chunk in data.win and maps (GroupID, AudioDataID) -> True Sound Name
fn parse_sond_manifest(data_win_path: &Path) -> Result<HashMap<(u32, u32), String>, String> {
    let bytes = fs::read(data_win_path).map_err(|e| e.to_string())?;

    let sond_pos = match bytes.windows(4).position(|w| w == b"SOND") {
        Some(pos) => pos,
        None => return Ok(HashMap::new()),
    };

    if sond_pos + 12 > bytes.len() {
        return Ok(HashMap::new());
    }

    let sond_count = u32::from_le_bytes(bytes[sond_pos + 8..sond_pos + 12].try_into().unwrap()) as usize;
    let sond_ptrs = sond_pos + 12;

    let mut map = HashMap::new();

    for i in 0..sond_count {
        let ptr_offset = sond_ptrs + (i * 4);
        if ptr_offset + 4 > bytes.len() { break; }

        let entry_pos = u32::from_le_bytes(bytes[ptr_offset..ptr_offset + 4].try_into().unwrap()) as usize;
        if entry_pos + 36 > bytes.len() { continue; }

        let name_ptr = u32::from_le_bytes(bytes[entry_pos..entry_pos + 4].try_into().unwrap()) as usize;
        let file_ptr = u32::from_le_bytes(bytes[entry_pos + 12..entry_pos + 16].try_into().unwrap()) as usize;
        
        // Group ID is at +28 (or +32), Audio ID is at +32 (or +36)
        let group_id = u32::from_le_bytes(bytes[entry_pos + 28..entry_pos + 32].try_into().unwrap());
        let audio_id = u32::from_le_bytes(bytes[entry_pos + 32..entry_pos + 36].try_into().unwrap());

        let mut sound_name = read_gm_string(&bytes, name_ptr);

        // Fallback to filename string if asset name has an extension or is missing
        if sound_name.is_none() || sound_name.as_ref().map_or(true, |s| s.contains('.')) {
            if let Some(file_str) = read_gm_string(&bytes, file_ptr) {
                let clean_file = file_str.split('.').next().unwrap_or(&file_str).to_string();
                if !clean_file.is_empty() {
                    sound_name = Some(clean_file);
                }
            }
        }

        if let Some(name) = sound_name {
            map.insert((group_id, audio_id), name);
        }
    }

    Ok(map)
}

/// Generic AUDO chunk extractor for both data.win and audiogroupX.dat
fn extract_audo_chunk(
    file_path: &Path, 
    group_id: u32, 
    sond_map: &HashMap<(u32, u32), String>, 
    music_dir: &Path
) -> Result<usize, String> {
    let bytes = fs::read(file_path).map_err(|e| format!("Failed to read {}: {}", file_path.display(), e))?;

    let audo_pos = match bytes.windows(4).position(|w| w == b"AUDO") {
        Some(pos) => pos,
        None => return Ok(0),
    };

    if audo_pos + 12 > bytes.len() {
        return Ok(0);
    }

    let audo_count = u32::from_le_bytes(bytes[audo_pos + 8..audo_pos + 12].try_into().unwrap()) as usize;
    let audo_ptrs = audo_pos + 12;

    let mut extracted = 0;

    for i in 0..audo_count {
        let ptr_pos = audo_ptrs + (i * 4);
        if ptr_pos + 4 > bytes.len() { break; }

        let audio_offset = u32::from_le_bytes(bytes[ptr_pos..ptr_pos + 4].try_into().unwrap()) as usize;

        if audio_offset + 4 <= bytes.len() {
            let data_length = u32::from_le_bytes(bytes[audio_offset..audio_offset + 4].try_into().unwrap()) as usize;
            let start = audio_offset + 4;
            let end = start + data_length;

            if end <= bytes.len() {
                let raw_bytes = &bytes[start..end];

                if let Some((clean_bytes, ext)) = sanitize_audio_payload(raw_bytes) {
                    // Match against SOND map for this specific (group_id, audio_id)
                    let sound_name = sond_map
                        .get(&(group_id, i as u32))
                        .cloned()
                        .unwrap_or_else(|| format!("group{}_track_{}", group_id, i + 1));

                    let filename = format!("{}.{}", sound_name, ext);
                    let target_path = music_dir.join(&filename);

                    if fs::write(&target_path, clean_bytes).is_ok() {
                        println!("[Installer] Extracted [Group {}] -> music/{}: ({} KB)", group_id, filename, clean_bytes.len() / 1024);
                        extracted += 1;
                    }
                }
            }
        }
    }

    Ok(extracted)
}

/// Reads a GameMaker null-terminated or length-prefixed string safely
fn read_gm_string(bytes: &[u8], ptr: usize) -> Option<String> {
    if ptr + 4 > bytes.len() { return None; }

    let len = u32::from_le_bytes(bytes[ptr..ptr + 4].try_into().ok()?) as usize;
    if len > 0 && len < 256 {
        let start = ptr + 4;
        let end = start + len;
        if end <= bytes.len() {
            if let Ok(s) = std::str::from_utf8(&bytes[start..end]) {
                let clean = s.trim_matches('\0').trim().to_string();
                if !clean.is_empty() {
                    return Some(clean);
                }
            }
        }
    }

    if ptr < bytes.len() {
        let max_end = (ptr + 128).min(bytes.len());
        let slice = &bytes[ptr..max_end];
        if let Some(null_pos) = slice.iter().position(|&b| b == 0) {
            if null_pos > 0 {
                if let Ok(s) = std::str::from_utf8(&bytes[ptr..ptr + null_pos]) {
                    let clean = s.trim().to_string();
                    if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
                        return Some(clean);
                    }
                }
            }
        }
    }

    None
}

fn wait_for_exit() {
    println!("\nPress Enter to exit...");
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}