-- Node lib a static declaritive node register and handles campaign progression

log("--- NODELIB REGISTERING CUSTOM NODES ---")

NODE_REGISTRY = NODE_REGISTRY or {}

-- Types of battles (currently only standard is set up)
local function resolve_template_object(raw_template)
    if not raw_template then return "objMAP_BattleLevelCounter" end
    local t = string.lower(tostring(raw_template))

    if t == "boss" or t == "final_boss" or t == "finalboss" then
        return "objMAP_BattleFinalBoss"
    elseif t == "criminal" or t == "bounty" then
        return "objMAP_BattleCriminal"
    elseif t == "day" or t == "day_battle" then
        return "objMAP_BattleDayCounter"
    elseif t == "illegal" or t == "level" or t == "standard" then
        return "objMAP_BattleLevelCounter"
    elseif string.sub(t, 1, 6) == "objmap" then
        return raw_template
    else
        return "objMAP_BattleLevelCounter"
    end
end

local mods = get_mod_folders()

for i = 1, #mods do
    local m = mods[i]
    local json_string = read_content_file(m)

    if json_string ~= "" then
        local content = parse_json(json_string)
        if content and not content.entry_point then
            local nodes_list = {}
            if content.custom_nodes and type(content.custom_nodes) == "table" then
                nodes_list = content.custom_nodes
            elseif content.type_id then
                table.insert(nodes_list, content)
            end

            for n_idx = 1, #nodes_list do
                local item = nodes_list[n_idx]

                if item and item.type_id then
                    local type_id = item.type_id
                    local resolved_template = resolve_template_object(item.template_object or item.template)
                    -- Fields needed for static node registration 
                    NODE_REGISTRY[type_id] = {
                        type_id         = type_id,
                        template_object = resolved_template,
                        display_name    = item.display_name    or "",
                        text1           = item.text1           or "",
                        text2           = item.text2           or "",
                        opp_name        = item.opp_name        or "",
                        opp_parts       = item.opp_parts       or {}, -- { "Ring", "Disc", "Tip" }
                        opp_level       = item.opp_level       or 1,
                        opp_stats       = item.opp_stats       or {},
                        payout          = item.payout          or 100,
                        arena_gimmick   = item.arena_gimmick   or 0
                    }

                    log(string.format("Nodelib: Registered Node Type '%s' (Template: %s, Opponent: '%s')",
                        type_id, resolved_template, NODE_REGISTRY[type_id].opp_name))
                end
            end
        end
    end
end

-- Custom node spawner
function spawn_custom_node(x, y, type_id)
    local def = NODE_REGISTRY[type_id]
    local template_obj = "objMAP_BattleLevelCounter"

    if def and def.template_object then
        template_obj = def.template_object
    end

    -- Call the GML engine bridge function spawn_node
    spawn_node(x, y, type_id)
end

-- Node features/card placements
subscribe("on_node_setup", function(json_data)
    local node = parse_json(json_data)
    if not node or not node.node_type or not node.id then return end

    local def = NODE_REGISTRY[node.node_type]

    -- Auto-apply JSON-defined card text if present
    if def then
        -- Upper text
        if def.display_name and def.display_name ~= "" then
            modify_instance(node.id, "text0", "=", def.display_name)
        end
        -- Middle text
        if def.text1 and def.text1 ~= "" then
            modify_instance(node.id, "text1", "=", def.text1)
        end
        -- Bottom text
        if def.text2 and def.text2 ~= "" then
            modify_instance(node.id, "text2", "=", def.text2)
        end
    end
end)

-- Battle start up functions
subscribe("on_node_battle_start", function(json_data)
    local node = parse_json(json_data)
    if not node or not node.node_type then return end

    local def = NODE_REGISTRY[node.node_type]

    if def then
        log(string.format("[Nodelib Auto-Config] Applying battle setup for node type '%s'...", node.node_type))

        -- 1. Apply Custom Nametag
        if def.opp_name and def.opp_name ~= "" then
            modify_global_struct("global", "Opp_Name", def.opp_name)
        end

        -- 2. Apply Custom Blade Parts (Ring, Disc, Tip)
        if def.opp_parts and #def.opp_parts >= 3 then
            modify_global_struct("global", "Opp_Part0", def.opp_parts[1])
            modify_global_struct("global", "Opp_Part1", def.opp_parts[2])
            modify_global_struct("global", "Opp_Part2", def.opp_parts[3])
        end

        -- 3. Apply Opponent Level
        --Still in the works
        if def.opp_level then
            modify_global_struct("global", "Opp_Level", def.opp_level)
            modify_instance(node.id, "level", "=", def.opp_level)
        end

        -- 4. Apply Opponent Stats
        if def.opp_stats then
            if def.opp_stats.accel then modify_global_struct("global", "Opp_accel", def.opp_stats.accel) end
            if def.opp_stats.top_spin then modify_global_struct("global", "Opp_topSpin", def.opp_stats.top_spin) end
            if def.opp_stats.balance then modify_global_struct("global", "Opp_balance", def.opp_stats.balance) end
            if def.opp_stats.weight then modify_global_struct("global", "Opp_weightGrams", def.opp_stats.weight) end
        end

        -- 5. Apply Victory Reward Payout
        if def.payout then
            modify_global_struct("global", "NextPayout", def.payout)
            modify_instance(node.id, "payout", "=", def.payout)
        end

        -- 6. Apply Arena Gimmick
        if def.arena_gimmick and def.arena_gimmick > 0 then
            modify_global_struct("global", "ArenaGimmick", def.arena_gimmick)
        end
    end
end)

-- Campaign progression
-- "Campaign" = any set of stages 
CAMPAIGNS = CAMPAIGNS or {}
ACTIVE_CAMPAIGN_ID = nil
--Registers campaign with the manager
function register_campaign(campaign_id, stage_list)
    CAMPAIGNS[campaign_id] = {
        stages = stage_list,
        current_stage = 1
    }
    log(string.format("[Nodelib Campaign] Registered campaign '%s' with %d stage(s)", campaign_id, #stage_list))
end

function get_campaign_stage(campaign_id)
    local camp = CAMPAIGNS[campaign_id]
    return camp and camp.current_stage or nil
end

-- Find stage for custom nodes
local function find_stage_by_node_type(node_type)
    for campaign_id, camp in pairs(CAMPAIGNS) do
        for idx, stage in ipairs(camp.stages) do
            if stage.node_type == node_type then
                return campaign_id, camp, stage, idx
            end
        end
    end
    return nil
end

-- 1. CARD TEXT — fires for any registered campaign stage's node
subscribe("on_node_setup", function(json_data)
    local node = parse_json(json_data)
    if not node or not node.id or not node.node_type then return end

    local _, _, stage = find_stage_by_node_type(node.node_type)
    if stage and stage.card then
        if stage.card.text0 then modify_instance(node.id, "text0", "=", stage.card.text0) end
        if stage.card.text1 then modify_instance(node.id, "text1", "=", stage.card.text1) end
        if stage.card.text2 then modify_instance(node.id, "text2", "=", stage.card.text2) end
    end
end)

-- 2. BATTLE SETUP + IDENTITY TRACKING
subscribe("on_node_battle_start", function(json_data)
    local node = parse_json(json_data)
    ACTIVE_CAMPAIGN_ID = nil

    if not node or not node.node_type or node.node_type == "" then return end

    local campaign_id, camp, stage, idx = find_stage_by_node_type(node.node_type)
    if not campaign_id then return end

    if idx ~= camp.current_stage then
        log(string.format("[Nodelib Campaign] WARNING: node_type '%s' is stage %d but campaign '%s' is on stage %d — ignoring",
            node.node_type, idx, campaign_id, camp.current_stage))
        return
    end

    ACTIVE_CAMPAIGN_ID = campaign_id

    local opp = stage.opponent
    if opp then
        log(string.format("[Nodelib Campaign] Starting battle: %s (campaign '%s', stage %d)", opp.name or "?", campaign_id, idx))
        if opp.name then modify_global_struct("global", "Opp_Name", opp.name) end
        if opp.parts then
            modify_global_struct("global", "Opp_Part0", opp.parts[1] or "")
            modify_global_struct("global", "Opp_Part1", opp.parts[2] or "")
            modify_global_struct("global", "Opp_Part2", opp.parts[3] or "")
        end
        if opp.level then modify_global_struct("global", "Opp_Level", opp.level) end
        if opp.payout then modify_global_struct("global", "NextPayout", opp.payout) end
        if opp.arena_gimmick and opp.arena_gimmick > 0 then
            modify_global_struct("global", "ArenaGimmick", opp.arena_gimmick)
        end
    end
end)

subscribe("on_nametag_setup", function(json_data)
    local tag = parse_json(json_data)
    if not tag or not tag.id then return end

    if ACTIVE_CAMPAIGN_ID then
        local camp = CAMPAIGNS[ACTIVE_CAMPAIGN_ID]
        local stage = camp and camp.stages[camp.current_stage]
        if stage and stage.opponent and stage.opponent.name then
            modify_instance(tag.id, "nameText", "=", stage.opponent.name)
        end
    end
end)

-- 4. PROGRESSION + UNLOCKS
subscribe("on_match_end", function(json_data)
    local state = parse_json(json_data)
    local campaign_id = ACTIVE_CAMPAIGN_ID
    ACTIVE_CAMPAIGN_ID = nil  -- resets campaigns to make a cmpaign exclusive to it own mod

    if not campaign_id then return end
    local camp = CAMPAIGNS[campaign_id]
    if not camp then return end
    local stage = camp.stages[camp.current_stage]
    if not stage then return end

    if state and state.winner == 1 then
        log(string.format("[Nodelib Campaign] '%s' STAGE %d VICTORY!", campaign_id, camp.current_stage))

        if stage.unlock_parts then
            for _, part in ipairs(stage.unlock_parts) do
                modify_global_struct(string.gsub(part, " ", "_"), "inventoryNum", 1)
                log("[Nodelib Campaign] Unlocked part: " .. part)
            end
        end

        camp.current_stage = camp.current_stage + 1
        -- Sets up campaign completion
        local complete = camp.current_stage > #camp.stages
        if complete then
            log(string.format("[Nodelib Campaign] '%s' COMPLETE!", campaign_id))
        else
            log(string.format("[Nodelib Campaign] '%s' advanced to stage %d", campaign_id, camp.current_stage))
        end

        emit_event("on_campaign_stage_advanced", string.format(
            '{"campaign_id":"%s","new_stage":%d,"complete":%s}',
            campaign_id, camp.current_stage, tostring(complete)
        ))
    end
end)

log("--- NODELIB READY ---")