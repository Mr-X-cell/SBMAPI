
log("[Spartan Aphrodite] Mod loaded")

local SPEAR_EFFECT_ID = 9001
local BONUS_SPIN_DAMAGE = 3.0
local CHARGE_SPEED = 4.0

-- Can manually register parts without bladelib the following field are mandatory for all parts
add_part(
    "Spear",
    MOD_DIR .. "Spear.png",       -- MOD_DIR is set by the loader before this script runs
    "Phalanx Charge",
    "[SPINTIP] Locks onto the opponent and drives forward in a spear rush, dealing bonus damage on contact.",
    SPEAR_EFFECT_ID,              -- on_hit_id
    SPEAR_EFFECT_ID,              -- each_step_id (same ID — one ability, two hooks)
    10,                           -- price
    8.0,                          -- accel
    4.0,                          -- spin
    3.0,                          -- balance
    2.0,                          -- weight
    true                          -- unlocked
)

-- Keep the shared lookup tables consistent with what Bladelib would have set,
PART_IDS     = PART_IDS or {}
PART_TYPES   = PART_TYPES or {}
PART_PHYSICS = PART_PHYSICS or {}
PART_IDS["Spear"]     = SPEAR_EFFECT_ID
PART_TYPES["Spear"]   = "spintip"
PART_PHYSICS["Spear"] = {
    part_type        = "spintip",
    --These fields are optional if you want to include interactions with physicslib
    height_spacing   = 12.0,
    width_scale      = 0.9,
    perimeter_weight = 0.4
}

log("[Spartan Aphrodite] Registered 'Spear' manually with effect ID " .. tostring(SPEAR_EFFECT_ID))

--This hooks when a blade hits a power up box
subscribe("aura_hit", function(json_data)
    local data = parse_json(json_data)
    if not data then return end
    if data.effect_id ~= SPEAR_EFFECT_ID then return end  -- not our ability

    if not data.victim_id or data.victim_id <= 0 then return end

    local current_victim_spin = data.victim_spin or 0
    local new_spin = current_victim_spin - BONUS_SPIN_DAMAGE
    if new_spin < 0 then new_spin = 0 end

    log(string.format("[Spartan Aphrodite] Phalanx Charge connected! Victim spin %.2f -> %.2f",
        current_victim_spin, new_spin))

    modify_instance(data.victim_id, "spinSpeed", "=", new_spin)
end)


subscribe("aura_step", function(json_data)
    local data = parse_json(json_data)
    if not data then return end
    if data.effect_id ~= SPEAR_EFFECT_ID then return end  -- not our ability
    if not data.owner_id or data.owner_id <= 0 then return end

    local owner = data.owner
    if not owner then return end

    -- ONE-TIME DISCOVERY LOG: prints the full dump shape the first time
    -- this fires, so we can confirm/correct the field names below.
    if not _G.__SPARTAN_DUMP_LOGGED then
        _G.__SPARTAN_DUMP_LOGGED = true
        log("[Spartan Aphrodite][Discovery] owner dump: " .. json_data)
    end

    local opp = owner.nearestOpp
    if not opp or not owner.x or not owner.y or not opp.x or not opp.y then
        return  -- can't compute a direction without confirmed position fields
    end

    local dir = math_atan2(opp.y - owner.y, opp.x - owner.x)

    modify_instance(data.owner_id, "xspeed", "=", math_cos(dir) * CHARGE_SPEED)
    modify_instance(data.owner_id, "yspeed", "=", math_sin(dir) * CHARGE_SPEED)
end)