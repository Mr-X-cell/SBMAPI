log("Loaded slaypizza")

local map_node_spawned = false

--This is the set up for slaypizza stages and enemies. 
local SLAYPIZZA_STAGES = {
    {
        --Sets the node type to avoid conflict between mods
        node_type = "tony_boss",
        --Spawn coordinates
        spawn_x = 2789, spawn_y = 3655,
        --upper text = text0, Middle text = text1, Bottom text = text2
        card = { text0 = "Slayblade Pizza", text1 = "STAGE 1 BOSS", text2 = "REWARD: New part" },
        -- name sets the nametag, parts specifies the parts used if left blank it will be random, level is bugged so it will currently match the player level, payout determines the bet of the match.
        opponent = { name = "Tony", parts = {"Pepperoni Pizza"}, level = 5, payout = 0 },
        -- unlocks parts by name
        unlock_parts = {"Pepperoni Pizza"}
    },
    {
        node_type = "camilla_boss",
        spawn_x = 2739, spawn_y = 3655,
        card = { text0 = "Slayblade Pizza", text1 = "STAGE 2 BOSS", text2 = "REWARD: New part" },
        --arena gimmick specifies if a specific arena gimmick should be used (needs to be updated)
        opponent = { name = "Camilla", parts = {"Veggie Pizza"}, level = 10, payout = 0, arena_gimmick = 90 },
        unlock_parts = {"Veggie Pizza"}
    },
    {
        node_type = "mario_boss",
        spawn_x = 2739, spawn_y = 3655,
        card = { text0 = "Slayblade Pizza", text1 = "STAGE 3 BOSS", text2 = "REWARD: 3 New parts" },
        opponent = { name = "Mario", parts = {"Fish Pizza"}, level = 15, payout = 0, arena_gimmick = 90 },
        unlock_parts = {"Fish Pizza", "Stacked Pepperoni Pizza", "Stacked Veggie Pizza"}
    }
}


subscribe("on_game_init", function(json_data)
    if not register_campaign then
        log("[Slaypizza] ERROR: Nodelib's register_campaign() not found — is Nodelib installed?")
        return
    end
    --Registers the campaign
    -- Campaign = all battle stages in a mod
    register_campaign("slaypizza", SLAYPIZZA_STAGES)

    log("[Campaign Init] Locking campaign boss parts until defeated...")
    modify_global_struct("Pepperoni_Pizza", "inventoryNum", 0)
    modify_global_struct("Fish_Pizza", "inventoryNum", 0)
    modify_global_struct("Veggie_Pizza", "inventoryNum", 0)
    modify_global_struct("Stacked_Pepperoni_Pizza", "inventoryNum", 0)
    modify_global_struct("Stacked_Veggie_Pizza", "inventoryNum", 0)
end)

-- Sets up spawning for the nodes of this mod
local function check_and_spawn_stage_boss()
    if not map_node_spawned then
        local stage_num = get_campaign_stage("slaypizza")
        local stage = stage_num and SLAYPIZZA_STAGES[stage_num]
        if stage then
            map_node_spawned = true
            log(string.format("[Campaign Stage %d] Spawning %s's Boss Node at (%d, %d)...",
                stage_num, stage.opponent.name, stage.spawn_x, stage.spawn_y))
            spawn_custom_node(stage.spawn_x, stage.spawn_y, stage.node_type)
        end
    end
end

subscribe("on_node_created", function(json_data)
    local node = parse_json(json_data)

    -- Only respond to vanilla nodes to avoid infinite cascade loops
    if node and node.id and node.x and node.y then
        local is_vanilla_node = (node.node_type == nil or node.node_type == "")
        if is_vanilla_node then
            check_and_spawn_stage_boss()
        end
    end
end)

-- Reset map visit flag whenever returning from a battle
--Keeps from multiple nodes spawning on top of each other
subscribe("stadium_end", function(json)
    log("[Campaign] Returning to map. Resetting map spawn flag...")
    map_node_spawned = false
end)