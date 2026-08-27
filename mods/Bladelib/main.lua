-- Bladelib is the blade part manger/declarative json loader for custom blades/parts

log("--- BLADELIB PART INSTALLER STARTING ---")


PART_IDS     = PART_IDS or {}
PART_TYPES   = PART_TYPES or {}
PART_PHYSICS = PART_PHYSICS or {}

next_mod_id = 100.0

local mods = get_mod_folders()

for i = 1, #mods do
    local m = mods[i]
    local json_string = read_content_file(m)
    
    if json_string ~= "" then
        local content = parse_json(json_string)
        
        -- SAFEGUARD 1: Skip mod manifest files ("entry_point" belongs to manifests, not parts!)
        if content and not content.entry_point then
            
            -- Normalize single-part, multi-part, OR unified JSON into a uniform parts_list
            local parts_list = {}
            if content.parts and type(content.parts) == "table" then
                -- Unified format: { "parts": [ ... ], "custom_nodes": [ ... ] }
                parts_list = content.parts
            elseif content.name then
                -- Single-part format: { "name": "Part 1", ... }
                table.insert(parts_list, content)
            elseif type(content) == "table" and content[1] and content[1].name then
                -- Direct array format: [ { "name": "Part 1" }, { "name": "Part 2" } ]
                parts_list = content
            end

            -- Process each part in the mod folder
            for p_idx = 1, #parts_list do
                local item = parts_list[p_idx]
                
                -- SAFEGUARD 2: Ensure the item has actual part properties
                if item and item.name and (item.part_type or item.stats or item.sprite or item.physics) then
                    local current_id = next_mod_id
                    next_mod_id = next_mod_id + 1.0
                    
                    local mod_sprite_path = "mods/" .. m .. "/" .. (item.sprite or "")

                    -- 1. Normalize Part Category Type (ARING, WRING, SPINTIP)
                    local raw_type = string.lower(item.part_type or "aring")
                    local normalized_type = "aring"
                    local type_tag = "[ARING]"

                    if raw_type == "wring" or raw_type == "disc" or raw_type == "ratchet" then
                        normalized_type = "wring"
                        type_tag = "[WRING]"
                    elseif raw_type == "spintip" or raw_type == "tip" or raw_type == "driver" then
                        normalized_type = "spintip"
                        type_tag = "[SPINTIP]"
                    end

                    -- 2. CONDITIONAL ABILITY CHECK
                    local has_ability = (item.ability ~= nil) and (item.ability.name ~= nil) and (item.ability.name ~= "")
                    local on_hit_id = 0.0
                    local ability_name = "None"
                    local ability_desc = ""

                    if has_ability then
                        on_hit_id    = current_id
                        ability_name = item.ability.name
                        ability_desc = item.ability.description or ""
                    end

                    local mod_desc = type_tag .. " " .. ability_desc

                    -- Checks if part starts unlocked or locked from the start of the game (default: true if omitted/nil)
                    local is_unlocked = (item.unlocked == nil) or (item.unlocked == true)

                    -- 3. Register part with GameMaker engine note: some are not necisary 
                    add_part(
                        item.name,
                        normalized_type,
                        mod_sprite_path,
                        ability_name,
                        mod_desc,
                        on_hit_id,
                        0.0,
                        item.price or 10,
                        item.stats and item.stats.accel or 0,
                        item.stats and item.stats.spin or 0,
                        item.stats and item.stats.balance or 0,
                        item.stats and item.stats.weight or 0,
                        is_unlocked
                    )

                    -- 4. Save to Global Lua Tables
                    PART_IDS[item.name]   = current_id
                    PART_TYPES[item.name] = normalized_type

                    -- 5. Store 3D Physics Dimensions & Mass Dispersion
                    local phys = item.physics or {}
                    PART_PHYSICS[item.name] = {
                        part_type        = normalized_type,
                        height_spacing   = phys.height_spacing   or (item.height_spacing or 10.0),
                        width_scale      = phys.width_scale      or (item.width_scale or 1.0),
                        scrape_angle     = phys.scrape_angle     or (item.scrape_angle or 18.0),
                        perimeter_weight = phys.perimeter_weight or (item.perimeter_weight or 0.5)
                    }

                    if has_ability then
                        log(string.format("Bladelib: Registered '%s' (ID %.0f, Type: %s, Ability: '%s') -> Height: %.1fpx, Scale: %.2fx",
                            item.name, current_id, normalized_type, ability_name, PART_PHYSICS[item.name].height_spacing, PART_PHYSICS[item.name].width_scale))
                    else
                        log(string.format("Bladelib: Registered '%s' (ID %.0f, Type: %s, No Ability) -> Height: %.1fpx, Scale: %.2fx",
                            item.name, current_id, normalized_type, PART_PHYSICS[item.name].height_spacing, PART_PHYSICS[item.name].width_scale))
                    end

                    -- 6. Broadcast event
                    local payload = string.format('{"name":"%s", "folder":"%s", "type":"%s", "has_ability":%s, "on_hit_id":%f}', 
                        item.name, m, normalized_type, tostring(has_ability), current_id)
                    emit_event("on_part_registered", payload)
                end
            end
        end
    end
end

log("--- BLADELIB READY ---")