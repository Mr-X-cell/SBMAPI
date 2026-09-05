use mlua::{Function, Lua, LuaSerdeExt, StdLib, Table, Value as LuaValue};
use semver::{Version,VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use solvent::DepGraph;
use std::collections::{HashMap, HashSet};
use std::{env, panic};
use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::c_char;
use std::sync::{Mutex, MutexGuard};

const DEFAULT_APP_ID: &str = "4117730";

// --- DATA STRUCTURES ---

#[derive(Serialize, Clone, Debug)]
struct Override {
    target: String,
    key: String,
    val: JsonValue,
}

#[derive(Serialize, Clone, Debug)]
struct LocEntry {
    key: String,
    lang: String,
    text: String,
}

#[derive(Serialize, Clone, Debug)]
struct CustomLanguage {
    id: i32,
    code: String,
    display_name: String,
    base_lang: String,
}

#[derive(Serialize, Clone, Debug)]
struct NewPart {
    name: String,
    part_type: String,
    sprite_path: String,
    ability_name: String,
    ability_desc: String,
    on_hit_id: f64,
    each_step_id: f64,
    price: f64,
    accel: f64,
    top_spin: f64,
    balance: f64,
    weight: f64,
    unlocked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct StadiumGimmick {
    sprite_name: String,
    sprite_path: String,
    ox: f64,
    oy: f64,
}

#[derive(Serialize, Clone, Debug)]
struct InstanceMutation {
    instance_id: f64,
    var_name: String,
    op: String,
    value: JsonValue,
}

#[derive(Serialize, Clone, Debug)]
struct AuraSpawn {
    x: f64,
    y: f64,
    target_id: f64,
    sprite: String,
    on_hit: f64,
    each_step: f64,
}

#[derive(Serialize, Clone, Debug)]
struct SpawnCommand {
    object_type: String,
    x: f64,
    y: f64,
    sprite_name: String,
    scale: f64,
    angle: f64,
    weight: f64,
}

#[derive(Serialize, Clone, Debug)]
struct NodeSpawnCommand {
    x: f64,
    y: f64,
    node_type: String,
}

#[derive(Serialize, Clone, Debug)]
struct DrawCommand {
    r#type: String,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    w: f64,
    color: u32,
    alpha: f64,
    blend: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct ModManifest {
    manifest_version: Version,
    name: String,
    version: Version,
    #[serde(default = "default_author")]
    author: String,
    entry_point: String,
    // Lower loads first. Core libraries (Menulib, NodeLib, Bladelib, etc.) should
    // set this low (e.g. 0-10) in their manifest.json. Regular mods can omit it
    // and get the default below, which loads after any declared library.
    // Manifest 1.0.0 compat
    #[serde(default = "default_priority")]
    priority: i32,

    // Specify dependency version constraints in JSON with the form
    //  "depends": ["Bladelib>1.0.0","Stadiumlib~1.0.0"]
    // If a mod uses an older manifest version and it is a dependency of another mod,
    // a warning will issue. If a mod with an older manifest version is an older
    // version, it will be loaded after all of the newer manifest mods to
    // naively attempt compatibility.
    // Manifest 1.1.0
    #[serde(default = "default_deps")]
    depends: HashSet<Dep>,
}

impl PartialEq for ModManifest {
    fn eq(&self, other: &Self) -> bool {
        // HashSet<_> compares element-wise, and Dep derives Eq
        self.depends == other.depends
    }
}

impl Eq for ModManifest {}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(try_from = "&str")]
struct Dep {
    name: String,
    constraint: VersionReq,
}

impl<'a> TryFrom<&'a str> for Dep {
    type Error = &'static str;

    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        // Example: Bladelib~1.0.0
        //          Physicslib =1.2.5
        //          stadiumlib > 1.0.2
        let re = regex::Regex::new(r"(\w*)\s?((?:>=|<=|[\^<>=~])\s?[\d\.]+|\*)").unwrap();
        let Some(caps) = re.captures(value) else {
            return Err("Error in dependency string: unable to match both dependency name and constraint");
        };
        if let Ok(c) = VersionReq::parse(&caps[2]) {
            Ok(Self {
                name: caps[1].to_string(),
                constraint: c
            })
        } else {
            Err("Error in dependency string: failed to parse version")
        }
        
    }
}

fn default_deps() -> HashSet<Dep> {
    HashSet::new()
}

fn default_author() -> String {
    "Unknown".to_string()
}

fn default_priority() -> i32 {
    100
}

fn mod_log(msg: &str) {
    println!("{}", msg);
}

fn safe_cstring_ptr(json_str: String, storage: &Mutex<CString>) -> *const c_char {
    let safe_str = json_str.replace('\0', "");
    let c_str = CString::new(safe_str).unwrap_or_else(|_| CString::new("[]").unwrap());
    let ptr = c_str.as_ptr();
    if let Ok(mut guard) = storage.lock() {
        *guard = c_str;
    }
    ptr
}

// --- GLOBAL BUFFERS ---

lazy_static::lazy_static! {
    static ref LOC_QUEUE: Mutex<Vec<LocEntry>> = Mutex::new(Vec::new());
    static ref JSON_PTR_LOC: Mutex<CString> = Mutex::new(CString::new("").unwrap());

    static ref LANG_COUNTER: Mutex<i32> = Mutex::new(100);
    static ref CUSTOM_LANGUAGES: Mutex<Vec<CustomLanguage>> = Mutex::new(Vec::new());
    static ref JSON_PTR_LANGS: Mutex<CString> = Mutex::new(CString::new("").unwrap());

    static ref OVERRIDES: Mutex<Vec<Override>> = Mutex::new(Vec::new());
    static ref NEW_PARTS: Mutex<Vec<NewPart>> = Mutex::new(Vec::new());
    static ref STADIUM_GIMMICKS: Mutex<Vec<StadiumGimmick>> = Mutex::new(Vec::new());
    static ref MUTATION_QUEUE: Mutex<Vec<InstanceMutation>> = Mutex::new(Vec::new());
    static ref DRAW_QUEUE: Mutex<Vec<DrawCommand>> = Mutex::new(Vec::new());
    static ref AURA_QUEUE: Mutex<Vec<AuraSpawn>> = Mutex::new(Vec::new());
    static ref SPAWN_QUEUE: Mutex<Vec<SpawnCommand>> = Mutex::new(Vec::new());
    static ref NODE_SPAWN_QUEUE: Mutex<Vec<NodeSpawnCommand>> = Mutex::new(Vec::new());
    static ref LOADED_MODS: Mutex<Vec<ModManifest>> = Mutex::new(Vec::new());

    static ref GIMMICK_COUNTER: Mutex<i32> = Mutex::new(100);
    static ref GIMMICK_REGISTRY: Mutex<HashMap<String, i32>> = Mutex::new(HashMap::new());
    static ref REGISTERED_GIMMICKS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

    static ref JSON_PTR_MUTATIONS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_OVERRIDES: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_NEWPARTS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_STADIUMS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_AURAS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_SPAWNS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_NODE_SPAWNS: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_DRAW: Mutex<CString> = Mutex::new(CString::new("").unwrap());
    static ref JSON_PTR_MODS: Mutex<CString> = Mutex::new(CString::new("").unwrap());

    static ref LUA: Mutex<Lua> = Mutex::new(create_sandboxed_lua_state());
}

static RESERVED : [&str; 4] = ["Bladelib", "Physicslib", "Stadiumlib", "Nodelib"];

// --- LUA SANDBOX ---

fn create_sandboxed_lua_state() -> Lua {
    let lua = Lua::new_with(
        StdLib::MATH | StdLib::STRING | StdLib::TABLE,
        mlua::LuaOptions::default(),
    )
    .expect("Failed to initialize Lua state");

    {
        let globals = lua.globals();

        // 1. Logger
        let log_fn = lua
            .create_function(|_, msg: String| {
                mod_log(&format!("[Lua] {}", msg));
                Ok(())
            })
            .unwrap();
        globals.set("log", log_fn).unwrap();

        // 2. Event Registry Table
        let registry = lua.create_table().unwrap();
        globals.set("EVENT_REGISTRY", registry).unwrap();

        // 3. Event Subscriber
        let subscribe_fn = lua
            .create_function(|lua, (event_name, func): (String, Function)| {
                let registry: Table = lua.globals().get("EVENT_REGISTRY")?;
                let key = event_name.as_str();
                let list: Table = match registry.get::<_, Table>(key) {
                    Ok(t) => t,
                    Err(_) => {
                        let t = lua.create_table()?;
                        registry.set(key, &t)?;
                        t
                    }
                };
                let len = list.len()?;
                list.set(len + 1, func)?;
                Ok(())
            })
            .unwrap();
        globals.set("subscribe", subscribe_fn).unwrap();

        // 4. Event Emitter
        let emit_fn = lua
            .create_function(|lua, (event_name, json_data): (String, String)| {
                let registry: Table = lua.globals().get("EVENT_REGISTRY")?;
                if let Ok(list) = registry.get::<_, Table>(event_name.as_str()) {
                    let len = list.len()?;
                    for i in 1..=len {
                        if let Ok(func) = list.get::<_, Function>(i) {
                            if let Err(e) = func.call::<_, ()>(json_data.clone()) {
                                mod_log(&format!("[Lua Error] in event '{}': {}", event_name, e));
                            }
                        }
                    }
                }
                Ok(())
            })
            .unwrap();
        globals.set("emit_event", emit_fn).unwrap();

        // 5. Localization Injector
        let add_loc_fn = lua
            .create_function(|_, (key, lang, text): (String, String, String)| {
                LOC_QUEUE.lock().unwrap().push(LocEntry { key, lang, text });
                Ok(())
            })
            .unwrap();
        globals.set("add_translation", add_loc_fn).unwrap();

        // 6. Custom Language Registration
        let register_lang_fn = lua
            .create_function(|_, (code, display_name, base_lang): (String, String, String)| {
                let mut counter = LANG_COUNTER.lock().unwrap();
                let assigned_id = *counter;
                *counter += 1;

                CUSTOM_LANGUAGES.lock().unwrap().push(CustomLanguage {
                    id: assigned_id,
                    code,
                    display_name: display_name.clone(),
                    base_lang,
                });

                mod_log(&format!(
                    "[i18n] Registered custom language '{}' with ID {}",
                    display_name, assigned_id
                ));
                Ok(assigned_id as f64)
            })
            .unwrap();
        globals.set("register_language", register_lang_fn).unwrap();

        // 7. JSON Parser
        let parse_json_fn = lua
            .create_function(|lua, json_str: String| {
                let v: JsonValue = serde_json::from_str(&json_str).unwrap_or(JsonValue::Null);
                lua.to_value(&v)
            })
            .unwrap();
        globals.set("parse_json", parse_json_fn).unwrap();

        // 8. Mod Folders & File Reader
        let get_mod_folders_fn = lua
            .create_function(|lua, ()| {
                let list = lua.create_table()?;
                let mut path = env::current_exe().unwrap_or_default();
                path.pop();
                path.push("mods");
                if let Ok(entries) = fs::read_dir(path) {
                    let mut i = 1;
                    for entry in entries.flatten() {
                        if entry.path().is_dir() {
                            let name = entry.file_name().to_string_lossy().to_string();
                            list.set(i, name)?;
                            i += 1;
                        }
                    }
                }
                Ok(list)
            })
            .unwrap();
        globals.set("get_mod_folders", get_mod_folders_fn).unwrap();

        let read_content_file_fn = lua
            .create_function(|_, folder: String| {
                let mut path = env::current_exe().unwrap_or_default();
                path.pop();
                path.push("mods");
                path.push(&folder);

                let content_p = path.join("content.json");
                if content_p.exists() && content_p.is_file() {
                    return Ok(fs::read_to_string(content_p).unwrap_or_default());
                }

                if let Ok(entries) = fs::read_dir(&path) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file()
                            && p.extension().map_or(false, |ext| ext == "json")
                            && p.file_name().unwrap_or_default() != "manifest.json"
                            && p.file_name().unwrap_or_default() != "lang.json"
                        {
                            return Ok(fs::read_to_string(p).unwrap_or_default());
                        }
                    }
                }
                Ok(String::new())
            })
            .unwrap();
        globals.set("read_content_file", read_content_file_fn).unwrap();

        let read_mod_file_fn = lua
            .create_function(|_, (folder, filename): (String, String)| {
                let clean_file = filename.replace("..", "").replace('\\', "/");
                let mut path = env::current_exe().unwrap_or_default();
                path.pop();
                path.push("mods");
                path.push(&folder);
                path.push(&clean_file);

                if path.exists() && path.is_file() {
                    return Ok(fs::read_to_string(path).unwrap_or_default());
                }
                Ok(String::new())
            })
            .unwrap();
        globals.set("read_mod_file", read_mod_file_fn).unwrap();

        // 9. Instance Mutation
        let modify_instance_fn = lua
            .create_function(
                |lua, (id, var_name, op, value): (f64, String, String, LuaValue)| {
                    if id > 0.0 {
                        let json_val: JsonValue = lua.from_value(value).unwrap_or(JsonValue::Null);
                        MUTATION_QUEUE.lock().unwrap().push(InstanceMutation {
                            instance_id: id,
                            var_name,
                            op,
                            value: json_val,
                        });
                    }
                    Ok(())
                },
            )
            .unwrap();
        globals.set("modify_instance", modify_instance_fn).unwrap();

        // 10. Spawners
        let spawn_aura_fn = lua
            .create_function(|_, (x, y, target_id, on_hit): (f64, f64, f64, f64)| {
                AURA_QUEUE.lock().unwrap().push(AuraSpawn {
                    x,
                    y,
                    target_id,
                    sprite: "sprAura_DamageAura".to_string(),
                    on_hit,
                    each_step: 0.0,
                });
                Ok(())
            })
            .unwrap();
        globals.set("spawn_aura", spawn_aura_fn).unwrap();

        let spawn_obj_fn = lua
            .create_function(
                |_,
                 (object_type, x, y, sprite_name, scale, angle, weight): (
                    String,
                    f64,
                    f64,
                    String,
                    f64,
                    f64,
                    f64,
                )| {
                    SPAWN_QUEUE.lock().unwrap().push(SpawnCommand {
                        object_type,
                        x,
                        y,
                        sprite_name,
                        scale,
                        angle,
                        weight,
                    });
                    Ok(())
                },
            )
            .unwrap();
        globals.set("spawn_object", spawn_obj_fn).unwrap();

        let spawn_node_fn = lua
            .create_function(|_, (x, y, node_type): (f64, f64, String)| {
                NODE_SPAWN_QUEUE
                    .lock()
                    .unwrap()
                    .push(NodeSpawnCommand { x, y, node_type });
                Ok(())
            })
            .unwrap();
        globals.set("spawn_node", spawn_node_fn).unwrap();

        // 11. Draw Commands
        let draw_line_fn = lua
            .create_function(
                |_,
                 (x1, y1, x2, y2, w, color, alpha, blend): (
                    f64,
                    f64,
                    f64,
                    f64,
                    f64,
                    i64,
                    f64,
                    i64,
                )| {
                    DRAW_QUEUE.lock().unwrap().push(DrawCommand {
                        r#type: "line".to_string(),
                        x1,
                        y1,
                        x2,
                        y2,
                        w,
                        color: color as u32,
                        alpha,
                        blend: blend as i32,
                    });
                    Ok(())
                },
            )
            .unwrap();
        globals.set("draw_line", draw_line_fn).unwrap();

        // 12. Gimmick Registration
        let register_gimmick_fn = lua
            .create_function(|_, name: String| {
                let mut registry = GIMMICK_REGISTRY.lock().unwrap();
                if let Some(&id) = registry.get(&name) {
                    return Ok(id as f64);
                }
                let mut counter = GIMMICK_COUNTER.lock().unwrap();
                let assigned_id = *counter;
                registry.insert(name, assigned_id);
                *counter += 1;
                REGISTERED_GIMMICKS.lock().unwrap().push(assigned_id);
                Ok(assigned_id as f64)
            })
            .unwrap();
        globals.set("register_arena_gimmick", register_gimmick_fn).unwrap();

        // 13. Global Overrides
        let modify_global_fn = lua
            .create_function(|lua, (target, key, val): (String, String, LuaValue)| {
                let json_val: JsonValue = lua.from_value(val).unwrap_or(JsonValue::Null);
                OVERRIDES.lock().unwrap().push(Override {
                    target,
                    key,
                    val: json_val,
                });
                Ok(())
            })
            .unwrap();
        globals.set("modify_global_struct", modify_global_fn).unwrap();

        // 14. Add Custom Blade Part (Exact 13 Arguments Matching bladelib.lua)
        let add_part_fn = lua
            .create_function(
                |_,
                 (
                    name,
                    part_type,
                    spr,
                    abl_n,
                    abl_d,
                    on_h,
                    each_s,
                    price,
                    acc,
                    spin,
                    bal,
                    weight,
                    unlocked,
                ): (
                    String,
                    String,
                    String,
                    String,
                    String,
                    f64,
                    f64,
                    f64,
                    f64,
                    f64,
                    f64,
                    f64,
                    Option<bool>,
                )| {
                    let is_unlocked = unlocked.unwrap_or(true);
                    NEW_PARTS.lock().unwrap().push(NewPart {
                        name,
                        part_type,
                        sprite_path: spr,
                        ability_name: abl_n,
                        ability_desc: abl_d,
                        on_hit_id: on_h,
                        each_step_id: each_s,
                        price,
                        accel: acc,
                        top_spin: spin,
                        balance: bal,
                        weight,
                        unlocked: is_unlocked,
                    });
                    Ok(())
                },
            )
            .unwrap();
        globals.set("add_part", add_part_fn).unwrap();

        // Math Helpers
        globals
            .set(
                "math_hypot",
                lua.create_function(|_, (x, y): (f64, f64)| Ok(x.hypot(y)))
                    .unwrap(),
            )
            .unwrap();
        globals
            .set(
                "math_atan2",
                lua.create_function(|_, (y, x): (f64, f64)| Ok(y.atan2(x)))
                    .unwrap(),
            )
            .unwrap();
        globals
            .set(
                "math_cos",
                lua.create_function(|_, rad: f64| Ok(rad.cos()))
                    .unwrap(),
            )
            .unwrap();
        globals
            .set(
                "math_sin",
                lua.create_function(|_, rad: f64| Ok(rad.sin()))
                    .unwrap(),
            )
            .unwrap();
    }

    lua
}

// --- C EXPORTS (GML BRIDGE) ---

#[no_mangle]
pub extern "C" fn bridge_log(msg: *const c_char) -> f64 {
    if !msg.is_null() {
        let c_str = unsafe { CStr::from_ptr(msg) };
        if let Ok(text) = c_str.to_str() {
            mod_log(&format!("[GML] {}", text));
        }
    }
    1.0
}

#[no_mangle]
pub extern "C" fn init_mod_loader() -> f64 {
    mod_log("[SBMAPI] Initializing LuaJIT Mod Loader...");

    env::set_var("SteamAppId", DEFAULT_APP_ID);
    env::set_var("SteamGameId", DEFAULT_APP_ID);

    let mut path = env::current_exe().unwrap_or_default();
    path.pop();
    path.push("mods");

    if !path.exists() {
        mod_log("[Error] /mods folder missing.");
        return 0.0;
    }

    let lua = LUA.lock().unwrap();
    let mut loaded_mods = LOADED_MODS.lock().unwrap();
    loaded_mods.clear();

    if let Ok(entries) = fs::read_dir(path) {
        let mod_dirs: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();

        // Parse every manifest up front so we can sort by an explicit, declared
        // priority instead of guessing intent from the folder name on disk.
        // Folder names (Steam Workshop IDs, zip-extracted names, etc.) don't
        // reliably contain "lib"/"menu" even for mods that ARE libraries, so a
        // substring-based sort silently falls back to plain alphabetical order
        // and libraries can end up loading after mods that depend on them.
        let mut parsed: Vec<(std::path::PathBuf, ModManifest)> = Vec::new();
        for p in mod_dirs {
            let manifest_p = p.join("manifest.json");
            if !manifest_p.exists() {
                continue;
            }

            let content = fs::read_to_string(&manifest_p).unwrap_or_default();
            let manifest: ModManifest = match serde_json::from_str::<ModManifest>(content.trim_start_matches('\u{feff}')) {
                Ok(m) => {
                    mod_log(&format!("[SBMAPI] Found mod {} v{} with manifest {}", m.name, m.version, m.manifest_version));
                    m
                },
                Err(e) => {
                    mod_log(&format!(
                        "[Error] Failed to parse manifest in {:?}: {}",
                        p.file_name().unwrap_or_default(),
                        e
                    ));
                    continue;
                }
            };
            // Core deps probably won't have deps, but others are more likely to
            if !manifest.depends.is_empty() {
                if manifest.manifest_version.lt(&Version::parse("1.1.0").unwrap()) {
                    mod_log(&format!("[SBMAPI] Warning: Mod {} has dependencies but an outdated manifest version. Is this an error?", manifest.name));
                }
                mod_log(&format!("[SBMAPI-Verbose] Mod {:?} has dependencies {:#?}", manifest.name, manifest.depends.clone().into_iter().map(|e| e.name + &e.constraint.to_string()).collect::<Vec<String>>()));
            } else if !RESERVED.contains(&manifest.name.as_str()) {
                mod_log(&format!("[SBMAPI] Warning: Mod {} has no dependencies. Is this an error?", manifest.name));
            }

            parsed.push((p, manifest));
        }

        // TODO: This is a brittle pattern for handling manifest_version inconsistencies and won't scale.
        // To scale it anyway, add an 'if' check above the min compat version and 
        // change behavior accordingly.
        let compat = &Version::parse("1.1.0").unwrap();
        let mut manifest_base = Vec::new();
        let mut manifest_1_1_0_deps: DepGraph<(&std::path::PathBuf, &ModManifest)> = DepGraph::new();
        let mut manifest_1_1_0 = Vec::new();
        'leaf: for (p, manifest) in &parsed {
            if manifest.manifest_version.ge(compat) {
                mod_log(&format!("[SBMAPI-Verbose] Examining dependencies for mod {}", manifest.name));

                // Mod had no dependencies but add to loader list anyway
                if manifest.depends.is_empty() {
                    manifest_1_1_0_deps.register_node((p, manifest));
                    manifest_1_1_0.push((p, manifest));
                    continue 'leaf;
                }

                for d in &manifest.depends {
                    // Get ModManifest of dependency name
                    if let Some((realized_path, realized_dep)) = parsed.iter()
                        .find_map(|(dep_path, e)| {
                        if e.name == d.name {
                            Some((dep_path, e))
                        } else {
                            None
                        }
                    }) 
                    {
                        // If dep exists but is an older manifest ver, need to update spec
                        if realized_dep.manifest_version.lt(compat) {
                            mod_log(&format!("[SBMAPI] Library mod {:?} was specified with an outdated manifest version. Ask the developer to update it.", realized_dep.name));
                        }
                        
                        if d.constraint.matches(&realized_dep.version) {
                            mod_log(&format!("[SBMAPI-Verbose] Registering dependency {} v{} of at least {}", realized_dep.name, realized_dep.version, manifest.name));
                            manifest_1_1_0_deps.register_dependency((p, manifest), (realized_path, realized_dep));
                        } else {
                            mod_log(&format!("[Warning] Skipping Mod {}. It has dependency {}{}, which the found version {} does not satisfy.", manifest.name, d.name, d.constraint, realized_dep.version));
                            continue 'leaf;
                        }
                    } else {
                        // Dependency did not exist. Assume hard dependency, 
                        // i.e. mod will not run without it.
                        mod_log(&format!("[Warning] Skipping Mod {}. It has dependency {}{}, which was not found.", manifest.name, d.name, d.constraint));
                        continue 'leaf;
                    }
                }

                // Nothing resulted in a skip so add mod to loader list
                manifest_1_1_0.push((p, manifest));
            } else if manifest.manifest_version.ge(&Version::parse("1.0.0").unwrap()) {
                manifest_1_1_0_deps.register_node((p, manifest));
                manifest_base.push((p, manifest));
            } 
        }

        // Lower priority loads first; ties break alphabetically by mod name so
        // order stays deterministic across runs regardless of folder names.
        manifest_base.sort_by(|(_, a), (_, b)| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        
        // Load 1.0.0 mods after 1.1.0 mods
        manifest_1_1_0.extend(manifest_base);

        'leaf: for (p, manifest) in manifest_1_1_0 {
            mod_log(&format!("[SBMAPI-Verbose] Starting dependency chain for {}", manifest.name));

            // Load all dependencies of mod, then the mod
            let mut iterated_mods: Vec<(&std::path::PathBuf, &ModManifest)> = Vec::new();
            let mut entry = false;
            for guard in manifest_1_1_0_deps.dependencies_of(&(p, manifest)).unwrap() {
                entry = true;
                match guard {
                    Ok((dep_path, dep)) => {
                        
                        iterated_mods.push((dep_path, dep));

                        if load_mod(dep_path, dep, &lua).is_ok() {
                            if dep.name != manifest.name {
                                mod_log(&format!("[SBMAPI-Verbose] Dependency {} satisfied for at least {}", dep.name, manifest.name));
                            }

                            loaded_mods.push(dep.to_owned().clone());
                        } else {
                            mod_log(&format!("[Error] Error loading dependency {} of mod {}. Skipping {}.", dep.name, manifest.name, manifest.name.clone()));
                            continue 'leaf;
                        }
                    },
                    Err(e) => panic!("[Error] Dependency error detected: {:?}", e),
                }
            }
            // Mods loaded will not be loaded again
            let _ = manifest_1_1_0_deps.mark_as_satisfied(&iterated_mods);

            if !entry {
                mod_log(&format!("[SBMAPI-Verbose] {}: Nothing to do.", manifest.name));
            }
        }
    }

    mod_log("[SBMAPI] LuaJIT Mod Loader Active.");
    1.0
}

fn load_mod(p: &std::path::Path, manifest: &ModManifest, lua: &MutexGuard<'static, Lua>) -> Result<(),()> {
    let lang_p = p.join("lang.json");
    if lang_p.exists() {
        if let Ok(lang_content) = fs::read_to_string(&lang_p) {
            if let Ok(dict) =
                serde_json::from_str::<HashMap<String, HashMap<String, String>>>(&lang_content)
            {
                let mut loc_queue = LOC_QUEUE.lock().unwrap();
                for (key, lang_map) in dict {
                    for (lang, text) in lang_map {
                        loc_queue.push(LocEntry {
                            key: key.clone(),
                            lang,
                            text,
                        });
                    }
                }
                mod_log(&format!("[i18n] Auto-loaded lang.json for {}", manifest.name));
            }
        }
    }

    let script_p = p.join(&manifest.entry_point);

    if !manifest.entry_point.ends_with(".lua") {
        mod_log(&format!(
            "[Skipped] {} (Non-Lua entry point: {})",
            manifest.name, manifest.entry_point
        ));
        return Err(())
    }

    let code = fs::read_to_string(&script_p).unwrap_or_default();
    let mod_dir_path = p.to_str().unwrap_or_default().replace('\\', "/") + "/";
    let _ = lua.globals().set("MOD_DIR", mod_dir_path);

    match lua.load(&code).set_name(&manifest.name).exec() {
        Ok(_) => mod_log(&format!("[LuaJIT] Loaded mod: {}", manifest.name)),
        Err(e) => mod_log(&format!("[Lua Error] in {}: {}", manifest.name, e)),
    }

    Ok(())
}

#[no_mangle]
pub extern "C" fn get_localization_json() -> *const c_char {
    let mut list = LOC_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    list.clear();
    safe_cstring_ptr(json, &JSON_PTR_LOC)
}

#[no_mangle]
pub extern "C" fn get_custom_languages_json() -> *const c_char {
    let list = CUSTOM_LANGUAGES.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    safe_cstring_ptr(json, &JSON_PTR_LANGS)
}

#[no_mangle]
pub extern "C" fn is_event_active(name: *const c_char) -> f64 {
    if name.is_null() {
        return 0.0;
    }
    let ev_name = unsafe { CStr::from_ptr(name).to_str().unwrap_or_default() };

    let lua = LUA.lock().unwrap();
    if let Ok(registry) = lua.globals().get::<_, Table>("EVENT_REGISTRY") {
        if let Ok(list) = registry.get::<_, Table>(ev_name) {
            if list.len().unwrap_or(0) > 0 {
                return 1.0;
            }
        }
    }
    0.0
}

#[no_mangle]
pub extern "C" fn emit_event(name: *const c_char, data: *const c_char) -> f64 {
    if name.is_null() || data.is_null() {
        return 0.0;
    }
    let ev_name = unsafe { CStr::from_ptr(name).to_str().unwrap_or_default() };
    let ev_data = unsafe { CStr::from_ptr(data).to_str().unwrap_or_default() };

    let lua = LUA.lock().unwrap();
    if let Ok(registry) = lua.globals().get::<_, Table>("EVENT_REGISTRY") {
        if let Ok(list) = registry.get::<_, Table>(ev_name) {
            let len = list.len().unwrap_or(0);
            for i in 1..=len {
                if let Ok(func) = list.get::<_, Function>(i) {
                    if let Err(e) = func.call::<_, ()>(ev_data.clone()) {
                        mod_log(&format!("[Lua Error] in event '{}': {}", ev_name, e));
                    }
                }
            }
        }
    }
    1.0
}

#[no_mangle]
pub extern "C" fn get_all_overrides() -> *const c_char {
    let mut list = OVERRIDES.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    list.clear();
    safe_cstring_ptr(json, &JSON_PTR_OVERRIDES)
}

#[no_mangle]
pub extern "C" fn get_new_parts_json() -> *const c_char {
    let list = NEW_PARTS.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    safe_cstring_ptr(json, &JSON_PTR_NEWPARTS)
}

#[no_mangle]
pub extern "C" fn get_loaded_mods_json() -> *const c_char {
    let list = LOADED_MODS.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    safe_cstring_ptr(json, &JSON_PTR_MODS)
}

#[no_mangle]
pub extern "C" fn get_stadium_gimmicks() -> *const c_char {
    let list = STADIUM_GIMMICKS.lock().unwrap();
    let json = serde_json::to_string(&*list).unwrap_or_else(|_| "[]".to_string());
    safe_cstring_ptr(json, &JSON_PTR_STADIUMS)
}

#[no_mangle]
pub extern "C" fn get_instance_mutations() -> *const c_char {
    let mut q = MUTATION_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*q).unwrap_or_else(|_| "[]".to_string());
    q.clear();
    safe_cstring_ptr(json, &JSON_PTR_MUTATIONS)
}

#[no_mangle]
pub extern "C" fn get_aura_spawns() -> *const c_char {
    let mut q = AURA_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*q).unwrap_or_else(|_| "[]".to_string());
    q.clear();
    safe_cstring_ptr(json, &JSON_PTR_AURAS)
}

#[no_mangle]
pub extern "C" fn get_spawn_commands() -> *const c_char {
    let mut q = SPAWN_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*q).unwrap_or_else(|_| "[]".to_string());
    q.clear();
    safe_cstring_ptr(json, &JSON_PTR_SPAWNS)
}

#[no_mangle]
pub extern "C" fn get_node_spawns() -> *const c_char {
    let mut q = NODE_SPAWN_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*q).unwrap_or_else(|_| "[]".to_string());
    q.clear();
    safe_cstring_ptr(json, &JSON_PTR_NODE_SPAWNS)
}

#[no_mangle]
pub extern "C" fn get_draw_commands() -> *const c_char {
    let mut q = DRAW_QUEUE.lock().unwrap();
    let json = serde_json::to_string(&*q).unwrap_or_else(|_| "[]".to_string());
    q.clear();
    safe_cstring_ptr(json, &JSON_PTR_DRAW)
}

#[no_mangle]
pub extern "C" fn get_random_gimmick(pool_type: f64) -> f64 {
    let mod_gimmicks = REGISTERED_GIMMICKS.lock().unwrap();
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let roll = (elapsed % 100) as u64;

    if pool_type == 2.0 {
        if !mod_gimmicks.is_empty() && roll < 35 {
            return mod_gimmicks[(elapsed % mod_gimmicks.len() as u128) as usize] as f64;
        } else if roll >= 35 && roll < 55 {
            return 5.0;
        }
    } else if pool_type == 1.0 {
        if !mod_gimmicks.is_empty() && roll < 10 {
            return mod_gimmicks[(elapsed % mod_gimmicks.len() as u128) as usize] as f64;
        }
    }
    0.0
}

#[no_mangle]
pub extern "C" fn get_mod_gimmick() -> f64 {
    let gimmicks = REGISTERED_GIMMICKS.lock().unwrap();
    if let Some(&first_id) = gimmicks.first() {
        first_id as f64
    } else {
        0.0
    }
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn DllMain(
    _: *mut std::ffi::c_void,
    _: u32,
    _: *mut std::ffi::c_void,
) -> i32 {
    1
}
