-- Stadium lib handles Gimmick Pools and stadium events


gimmick_pool = {}

--Gimmick registration
function add_to_gimmick_pool(gimmick_id, weight)
    local w = tonumber(weight) or 1.0
    table.insert(gimmick_pool, { id = gimmick_id, weight = w })
    log("[PoolLib-Lua] Registered Gimmick ID " .. tostring(gimmick_id) .. " (Weight: " .. tostring(w) .. ")")
end

-- Weighted Random Picker
function select_weighted_gimmick()
    local total_weight = 0.0
    for i = 1, #gimmick_pool do
        total_weight = total_weight + (gimmick_pool[i].weight or 0.0)
    end

    -- If no valid weights exist, fallback to 0.0 (Vanilla)
    if total_weight <= 0.0 then return 0.0 end

    -- Roll a random float between 0 and total_weight
    local roll = math.random() * total_weight
    local current_sum = 0.0

    for i = 1, #gimmick_pool do
        current_sum = current_sum + (gimmick_pool[i].weight or 0.0)
        if roll <= current_sum then
            return gimmick_pool[i].id
        end
    end

    return gimmick_pool[#gimmick_pool].id
end

subscribe("stadium_init", function(json)
    local info = parse_json(json)
    
    -- 1. Reset pool for this match
    gimmick_pool = {}

    -- 2. Ask all loaded stadium mods to add their IDs
    emit_event("on_register_gimmicks", "{}")

    -- Allows for setting custom pool percentage.
    local custom_chance = 1.0 

    local pool_size = #gimmick_pool


    if pool_size > 0 and math.random() < custom_chance then
        local selected_id = select_weighted_gimmick()

        if selected_id ~= 0.0 then
            log("[PoolLib-Lua] SUCCESS: Selected Gimmick ID " .. tostring(selected_id) .. " via Weighted Roll!")
            modify_global_struct("global", "mod_ArenaGimmick", selected_id)
        else
            log("[PoolLib-Lua] Selected Vanilla Stadium (ID 0).")
            modify_global_struct("global", "mod_ArenaGimmick", 0.0)
        end
    else
        log("[PoolLib-Lua] Roll failed. Using Vanilla Stadium (ID 0).")
        modify_global_struct("global", "mod_ArenaGimmick", 0.0)
    end
end)

log("[PoolLib-Lua] Dynamic Weighted Stadium Pooling Library Active.")
log("[PoolLib-Lua] Total Gimmicks in Pool: " .. tostring(pool_size))