-- Physics Tables
blade_z          = {}
blade_z_vel      = {}
blade_pitch      = {}
blade_pitch_vel  = {}
blade_roll       = {}
blade_roll_vel   = {}

local step_counter = 0


-- Camera controls
local max_bowl_slope       = 22.0  -- Max incline angle of stadium dish (deg)
local max_tilt_angle       = 20.0  -- Max velocity tilt angle in degrees
local tilt_sensitivity     = 0.35  -- Velocity-to-tilt multiplier
local gravity              = -0.8  -- 3D Z gravity force
local bounce_damp          = -0.35 -- Landing bounce elasticity
local tilt_blend_factor    = 0.40  -- 0.60 Stadium Slope + 0.40 Target/Mouse Steering Direction

local function extract_id(raw_id)
    if not raw_id then return nil end
    if type(raw_id) == "number" then return raw_id end
    local num = string.match(tostring(raw_id), "%d+")
    return num and tonumber(num) or raw_id
end

local function safe_hypot(x, y)
    if math_hypot then return math_hypot(x, y) end
    return math.sqrt(x * x + y * y)
end

--Part physics
local function get_equipped_part_dimensions(b)
    --these are the default part physics for the vanilla blades and modded blades with no physics
    local default_phys = { height_spacing = 10.0, width_scale = 1.0, scrape_angle = 18.0, perimeter_weight = 0.5 }

    local p0_name = (b.bladePart and b.bladePart[1] and b.bladePart[1].namePart) or "" -- Ring
    local p1_name = (b.bladePart and b.bladePart[2] and b.bladePart[2].namePart) or "" -- Disc
    local p2_name = (b.bladePart and b.bladePart[3] and b.bladePart[3].namePart) or "" -- Tip

    local phys0 = (PART_PHYSICS and PART_PHYSICS[p0_name]) or default_phys
    local phys1 = (PART_PHYSICS and PART_PHYSICS[p1_name]) or default_phys
    local phys2 = (PART_PHYSICS and PART_PHYSICS[p2_name]) or default_phys

    return {
        h0 = phys0.height_spacing or 10.0, -- Ring Height
        h1 = phys1.height_spacing or 10.0, -- Disc Height
        h2 = phys2.height_spacing or 10.0, -- Tip Height
        s0 = phys0.width_scale or 1.0, -- Ring Width
        s1 = phys1.width_scale or 1.0, -- Disc Width
        s2 = phys2.width_scale or 1.0, -- Tip Width
        pw0 = phys0.perimeter_weight or 0.5, -- Ring weight dispersion (used for point of inertia calculations)
        pw1 = phys1.perimeter_weight or 0.5, -- Disc weight dispersion (used for point of inertia calculations)
        pw2 = phys2.perimeter_weight or 0.5 -- Tip weight dispersion (used for point of inertia calculations)
    }
end

-- Center of mass parameters
local function calculate_blade_com(b, dim)
    local m0 = (b.bladePart and b.bladePart[1] and b.bladePart[1].add_weightGrams) or 5.0  -- Ring (1g - 10g)
    local m1 = (b.bladePart and b.bladePart[2] and b.bladePart[2].add_weightGrams) or 5.0  -- Disc (1g - 10g)
    local m2 = (b.bladePart and b.bladePart[3] and b.bladePart[3].add_weightGrams) or 2.0  -- Tip  (1g - 10g)

    local total_mass = math.max(1.0, 50.0 + m0 + m1 + m2) -- Base 50g + Part grams

    -- Height/Zheight calculations
    local z2 = 2.0                      -- Tip (Bottom Layer)
    local z1 = z2 + dim.h2              -- Disc (Middle Layer)
    local z0 = z1 + dim.h1              -- Ring (Top Layer)

    -- A. Vertical Center of Mass (Z-CoM)
    local z_com = ((m2 * z2) + (m1 * z1) + (m0 * z0)) / total_mass

    -- B. Horizontal Eccentricity (Off-Center Mass)
    local x0 = (b.bladePart and b.bladePart[1] and b.bladePart[1].mass_offset_x) or 0.0
    local y0 = (b.bladePart and b.bladePart[1] and b.bladePart[1].mass_offset_y) or 0.0
    local x1 = (b.bladePart and b.bladePart[2] and b.bladePart[2].mass_offset_x) or 0.0
    local y1 = (b.bladePart and b.bladePart[2] and b.bladePart[2].mass_offset_y) or 0.0
    local x2 = (b.bladePart and b.bladePart[3] and b.bladePart[3].mass_offset_x) or 0.0
    local y2 = (b.bladePart and b.bladePart[3] and b.bladePart[3].mass_offset_y) or 0.0

    local com_x = ((m0 * x0) + (m1 * x1) + (m2 * x2)) / total_mass
    local com_y = ((m0 * y0) + (m1 * y1) + (m2 * y2)) / total_mass
    local eccentricity = safe_hypot(com_x, com_y)

    -- C. Mass Dispersion / Moment of Inertia (0.0 = Center-Heavy, 1.0 = Perimeter-Heavy)
    local mass_dispersion = (dim.pw0 + dim.pw1 + dim.pw2) / 3.0

    return z_com, eccentricity, mass_dispersion, total_mass
end

-- Sets up movement in 3d space
function set_blade_3d_transform(inst_id, pitch, roll, yaw, shift_x, shift_y, z_height, dim)
    if not inst_id then return end
    modify_instance(inst_id, "rotX",   "=", pitch   or 0.0)
    modify_instance(inst_id, "rotY",   "=", roll    or 0.0)
    modify_instance(inst_id, "rotZ",   "=", yaw     or 0.0)
    modify_instance(inst_id, "shiftX", "=", shift_x or 0.0)
    modify_instance(inst_id, "shiftY", "=", shift_y or 0.0)

    if dim then
        modify_instance(inst_id, "partH0", "=", dim.h0)
        modify_instance(inst_id, "partH1", "=", dim.h1)
        modify_instance(inst_id, "partH2", "=", dim.h2)
        modify_instance(inst_id, "partS0", "=", dim.s0)
        modify_instance(inst_id, "partS1", "=", dim.s1)
        modify_instance(inst_id, "partS2", "=", dim.s2)
    end

    if z_height then
        modify_instance(inst_id, "zHeight", "=", math.max(0.0, z_height))
        modify_instance(inst_id, "z",       "=", math.max(0.0, z_height))
    end
end

-- Upperattack api for custom upper attacks
-- Still needs to be worked on and improved
function trigger_uppercut_launch(target_id, launch_force, tumble_force)
    local inst_id = extract_id(target_id)
    if not inst_id then return end
    local key = tostring(inst_id)

    local force  = launch_force or 12.0
    local tumble = tumble_force or 22.0

    blade_z_vel[key]     = force
    blade_pitch_vel[key] = (math.random() - 0.5) * 2.0 * tumble
    blade_roll_vel[key]  = (math.random() - 0.5) * 2.0 * tumble
end

-- Reset function
local function reset_physics_state(json)
    blade_z          = {}
    blade_z_vel      = {}
    blade_pitch      = {}
    blade_pitch_vel  = {}
    blade_roll       = {}
    blade_roll_vel   = {}
    step_counter     = 0
    log("[Physicslib] Engine state reset cleanly.")
end

subscribe("stadium_init", reset_physics_state)
subscribe("stadium_end", reset_physics_state)
subscribe("on_match_end", reset_physics_state)

-- Battle physics
subscribe("on_blade_step", function(json)
    local b = parse_json(json)
    local inst_id = b and extract_id(b.id)
    
    if inst_id then
        step_counter = step_counter + 1
        local key = tostring(inst_id)

        if b.bladePart then
            for part_idx = 0, 2 do
                local part = b.bladePart[part_idx + 1]
                if part then
                    local weight  = part.add_weightGrams or 5.0
                    local accel   = part.add_accel or 0.0
                    local spin    = part.add_topSpin or 0.0
                    local balance = part.add_balance or 0.0

                    modify_instance(inst_id, string.format("bladePart[%d].indWeight", part_idx), "=", weight)
                    modify_instance(inst_id, string.format("bladePart[%d].indAccel", part_idx), "=", accel)
                    modify_instance(inst_id, string.format("bladePart[%d].indSpin", part_idx), "=", spin)
                    modify_instance(inst_id, string.format("bladePart[%d].indBalance", part_idx), "=", balance)
                end
            end
        end

        -- A. Read Dimensions & Center of Mass
        local dim = get_equipped_part_dimensions(b)
        local z_com, eccentricity, mass_dispersion, total_mass = calculate_blade_com(b, dim)

        local bx = b.x or 2000.0
        local by = b.y or 2000.0
        local vx = b.xspeed or 0.0
        local vy = b.yspeed or 0.0
        local rpm = b.spinSpeed or 100.0

        local arena_cx   = b.arenaCentX or 2000.0
        local arena_cy   = b.arenaCentY or 2000.0
        local arena_size = b.arenaSize or 1600.0
        local half_radius = arena_size * 0.44

        -- B. DYNAMIC BLENDED TILT (STADIUM INCLINE + TARGET STEERING DIRECTION)
        -- Tilt to stadium center
        local dx = (bx - arena_cx) / half_radius
        local dy = (by - arena_cy) / half_radius
        
        dx = math.max(-1.0, math.min(1.0, dx))
        dy = math.max(-1.0, math.min(1.0, dy))

        local bowl_pitch = dy * max_bowl_slope
        local bowl_roll  = -dx * max_bowl_slope

        -- Mouse directionality
        local target_x = (b.target and b.target.x) or arena_cx
        local target_y = (b.target and b.target.y) or arena_cy
        
        local mouse_dx = target_x - bx
        local mouse_dy = target_y - by
        local mouse_dist = safe_hypot(mouse_dx, mouse_dy)

        local dir_x = mouse_dx / math.max(1.0, mouse_dist)
        local dir_y = mouse_dy / math.max(1.0, mouse_dist)

        local mouse_pitch = dir_y * 15.0
        local mouse_roll  = -dir_x * 15.0

        -- Add the two together
        local target_base_pitch = (bowl_pitch * (1.0 - tilt_blend_factor)) + (mouse_pitch * tilt_blend_factor)
        local target_base_roll  = (bowl_roll  * (1.0 - tilt_blend_factor)) + (mouse_roll  * tilt_blend_factor)

        -- GRAVITY & LANDING BOUNCE
        local z     = blade_z[key] or 0.0
        local z_vel = blade_z_vel[key] or 0.0
        
        local pitch     = blade_pitch[key] or target_base_pitch
        local pitch_vel = blade_pitch_vel[key] or 0.0
        
        local roll      = blade_roll[key] or target_base_roll
        local roll_vel  = blade_roll_vel[key] or 0.0

        if z > 0.0 or z_vel ~= 0.0 then
            z_vel = z_vel + gravity
            z = z + z_vel

            if z <= 0.0 then
                z = 0.0
                if math.abs(z_vel) > 2.0 then
                    z_vel = z_vel * bounce_damp
                    pitch_vel = pitch_vel + (math.random() - 0.5) * 8.0
                    roll_vel  = roll_vel  + (math.random() - 0.5) * 8.0
                else
                    z_vel = 0.0
                end
            end
        end

        blade_z[key]     = z
        blade_z_vel[key] = z_vel

        -- TOP-HEAVY TILT & VELOCITY TUMBLING
        local top_heavy_factor = z_com / 10.0
        local effective_tilt_sens = (tilt_sensitivity * top_heavy_factor) / math.max(0.5, total_mass / 50.0)

        local velocity_pitch = math.max(-max_tilt_angle, math.min(max_tilt_angle, -vy * effective_tilt_sens))
        local velocity_roll  = math.max(-max_tilt_angle, math.min(max_tilt_angle,  vx * effective_tilt_sens))

        local target_pitch = target_base_pitch + velocity_pitch
        local target_roll  = target_base_roll  + velocity_roll

        -- Apply tumbling momentum
        pitch = pitch + pitch_vel
        roll  = roll  + roll_vel

        pitch_vel = pitch_vel * 0.85
        roll_vel  = roll_vel  * 0.85

        -- Smooth recovery toward bowl surface alignment
        pitch = pitch + (target_pitch - pitch) * 0.15
        roll  = roll  + (target_roll  - roll)  * 0.15

        -- Base 2D Velocity Layer Shift
        local shift_x = (vx / 20.0) * 1.5
        local shift_y = (vy / 20.0) * 1.5

        -- Untested feature expect bugs
        if eccentricity > 0.05 then
            local spin_angle_rad = math.rad(b.image_angle or 0.0)
            local orbit_radius = eccentricity * 6.0 
            
            local axis_shift_x = math.cos(spin_angle_rad) * orbit_radius
            local axis_shift_y = math.sin(spin_angle_rad) * orbit_radius
            
            local wobble_pitch = math.sin(spin_angle_rad) * (eccentricity * 4.0)
            local wobble_roll  = math.cos(spin_angle_rad) * (eccentricity * 4.0)
            
            pitch   = pitch + wobble_pitch
            roll    = roll  + wobble_roll
            shift_x = shift_x + axis_shift_x
            shift_y = shift_y + axis_shift_y
        end
        if rpm < 40.0 then
            local wobble_time = step_counter * 0.22
            local wobble_intensity = (40.0 - rpm) * 0.30 * top_heavy_factor
            pitch = pitch + math.sin(wobble_time) * wobble_intensity
            roll  = roll  + math.cos(wobble_time) * wobble_intensity
        end

        -- Clamp total 3D angles
        pitch = math.max(-max_tilt_angle - 22.0, math.min(max_tilt_angle + 22.0, pitch))
        roll  = math.max(-max_tilt_angle - 22.0, math.min(max_tilt_angle + 22.0, roll))

        blade_pitch[key] = pitch
        blade_roll[key]  = roll

        -- Point of inertia stats calculations
        if rpm > 0.0 then
            -- 1. Flywheel Stamina: Outer mass dispersion preserves RPM (20% slower decay)
            local stamina_mult = 1.0 - ((mass_dispersion - 0.5) * 0.40)
            local base_spin_drain = 0.05 * stamina_mult
            
            modify_instance(inst_id, "spinSpeed", "-=", base_spin_drain)

            local attack_impulse_mult = 1.0 + ((0.5 - mass_dispersion) * 0.50) + (total_mass / 60.0)
            
            if mass_dispersion < 0.5 then
                modify_instance(inst_id, "maxMoveSpeed", "=", 100.0 * attack_impulse_mult)
            end
        end
        set_blade_3d_transform(inst_id, pitch, roll, 0.0, shift_x, shift_y, z, dim)
    end
end)

-- Drawing hook
local function handle_blade_draw(json)
    local b = parse_json(json)
    local inst_id = b and extract_id(b.id)
    
    if inst_id then
        local key = tostring(inst_id)
        local dim   = get_equipped_part_dimensions(b)
        local z     = blade_z[key]     or 0.0
        local pitch = blade_pitch[key] or 0.0
        local roll  = blade_roll[key]  or 0.0

        local vx = b.xspeed or 0.0
        local vy = b.yspeed or 0.0
        local shift_x = (vx / 20.0) * 1.5
        local shift_y = (vy / 20.0) * 1.5

        set_blade_3d_transform(inst_id, pitch, roll, 0.0, shift_x, shift_y, z, dim)
    end
end

subscribe("on_blade_draw", handle_blade_draw)

log("[Physicslib] Complete Master Physics Engine Active.")