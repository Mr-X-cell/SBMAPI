-- mods/Spartan Aphrodite/main.lua

log("[Spartan Aphrodite] Mod logic initialized.")

local spartan_on_hit_id = nil

-- 1. CAPTURE LINK: Listen for when Bladelib registers the Spartan Aphrodite part
subscribe("on_part_registered", function(json_str)
    local data = parse_json(json_str)
    if data and data.name == "Spartan Aphrodite" then
        spartan_on_hit_id = data.on_hit_id
        log(string.format("[Spartan Aphrodite] Linked 'Spear Thrust' move to on_hit_id: %.0f", spartan_on_hit_id))
    end
end)

-- 2. EXECUTE MOVE: Triggered on every blade collision in the arena
subscribe("aura_hit", function(json_str)
    local hit = parse_json(json_str)
    
    -- Check if the blade that hit has our Spear move attached!
    if hit and spartan_on_hit_id and hit.on_hit_id == spartan_on_hit_id then
        log("[Spartan Aphrodite] SPEAR THRUST ACTIVATED!")
        
        -- A. Deal extra burst damage or pierce
        spawn_aura(hit.x, hit.y, hit.target_id, 25.0)
        
        -- B. Lunge forward with momentum (Spear Thrust)
        modify_instance(hit.attacker_id, "xspeed", "*", 1.4)
        modify_instance(hit.attacker_id, "yspeed", "*", 1.4)
        
        -- C. Visual strike line / effect
        draw_line(hit.x, hit.y, hit.x + 40, hit.y - 20, 4, 16776960, 1.0, 0)
    end
end)