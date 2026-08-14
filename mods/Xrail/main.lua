-- Slayblades X-rails


blade_rail_states = {}

-- Standard Circular Rail
function draw_rail_sector(arena_x, arena_y, r_rail, tooth_len, start_deg, end_deg, color_track, color_rail)
    local prev_x = -1.0
    local prev_y = -1.0
    for a = start_deg, end_deg do
        local rad = math.rad(a)
        local tx = arena_x + r_rail * math.cos(rad)
        local ty = arena_y + r_rail * math.sin(rad)
        if prev_x ~= -1.0 then
            draw_line(prev_x, prev_y, tx, ty, 5.0, color_track, 0.65, 1)
        end
        prev_x = tx
        prev_y = ty

        if a % 3 == 0 then
            local x1 = arena_x + (r_rail - tooth_len / 2.0) * math.cos(rad)
            local y1 = arena_y + (r_rail - tooth_len / 2.0) * math.sin(rad)
            local x2 = arena_x + (r_rail + tooth_len / 2.0) * math.cos(rad)
            local y2 = arena_y + (r_rail + tooth_len / 2.0) * math.sin(rad)
            draw_line(x1, y1, x2, y2, 3.0, color_rail, 1.0, 0)
        end
    end
end

-- Rail with Inward-Curving Hooks
function draw_rail_with_hook(arena_x, arena_y, arena_size, r_out_m, r_hook_m, start_deg, end_deg, hook_span, hook_at_start, color_track, color_rail)
    local r_outer = arena_size * r_out_m
    local r_inner = arena_size * r_hook_m
    local tooth = arena_size * 0.015
    local prev_x = -1.0
    local prev_y = -1.0

    for a = start_deg, end_deg do
        local angle_f = a
        local rad = math.rad(angle_f)
        local r = r_outer

        if hook_at_start then
            if angle_f < (start_deg + hook_span) then
                local t = (angle_f - start_deg) / hook_span
                r = r_inner + (r_outer - r_inner) * t
            end
        else
            if angle_f > (end_deg - hook_span) then
                local t = (angle_f - (end_deg - hook_span)) / hook_span
                r = r_outer - (r_outer - r_inner) * t
            end
        end

        local tx = arena_x + r * math.cos(rad)
        local ty = arena_y + r * math.sin(rad)

        if prev_x ~= -1.0 then
            draw_line(prev_x, prev_y, tx, ty, 6.0, color_track, 0.7, 1)
        end
        prev_x = tx
        prev_y = ty

        if a % 4 == 0 then
            local x1 = arena_x + (r - tooth / 2.0) * math.cos(rad)
            local y1 = arena_y + (r - tooth / 2.0) * math.sin(rad)
            local x2 = arena_x + (r + tooth / 2.0) * math.cos(rad)
            local y2 = arena_y + (r + tooth / 2.0) * math.sin(rad)
            draw_line(x1, y1, x2, y2, 3.0, color_rail, 1.0, 0)
        end
    end
end


function calculate_xtreme_dash_lua(p_id, bx, by, cx, cy, arena_size, hsp, vsp, radius_mult, s1_s, s1_e, s2_s, s2_e, direction, spin_cost)
    if p_id == nil or p_id <= 0.0 then return end
    local id_key = tostring(p_id)
    local r_rail = arena_size * radius_mult
    local rail_min = r_rail * 0.94
    local rail_max = r_rail * 1.06

    -- Using fast math primitives from sddev.dll
    local dx = bx - cx
    local dy = by - cy
    local dist = math_hypot(dx, dy)
    local theta = math_atan2(dy, dx)
    local deg = (math.deg(theta)) % 360.0

    local is_in_sector = (deg >= s1_s and deg <= s1_e) or (s2_s ~= s2_e and deg >= s2_s and deg <= s2_e)
    local incoming_speed = math_hypot(hsp, vsp)

    if not blade_rail_states[id_key] then
        blade_rail_states[id_key] = { is_on_rail = false, speed = 0.0, current_angle = 0.0, charged = false }
    end
    local state = blade_rail_states[id_key]

    -- Entry Lock Phase
    if not state.is_on_rail then
        if dist > rail_min and dist < rail_max and is_in_sector and incoming_speed >= 11.0 then
            state.is_on_rail = true
            state.current_angle = theta
            state.speed = incoming_speed * 1.25

            if not state.charged and spin_cost > 0.0 then
                modify_instance(p_id, "spinSpeed", "+", -spin_cost)
                state.charged = true
            end
        end
    else
        -- Active Rail Travel & Snapping
        state.current_angle = state.current_angle + direction * (state.speed / r_rail)
        local next_spd = state.speed + 0.28
        state.speed = math.min(next_spd, 26.0)

        local cur_deg = (math.deg(state.current_angle)) % 360.0
        local still_in_sector = (cur_deg >= s1_s and cur_deg <= s1_e) or (s2_s ~= s2_e and cur_deg >= s2_s and cur_deg <= s2_e)

        local tx = cx + r_rail * math_cos(state.current_angle)
        local ty = cy + r_rail * math_sin(state.current_angle)
        modify_instance(p_id, "x", "=", tx)
        modify_instance(p_id, "y", "=", ty)

        local vx = -math_sin(state.current_angle) * direction * state.speed
        local vy = math_cos(state.current_angle) * direction * state.speed
        modify_instance(p_id, "xspeed", "=", vx)
        modify_instance(p_id, "yspeed", "=", vy)

        -- Launch / Ejection Phase
        if not still_in_sector then
            state.is_on_rail = false
            state.charged = false

            local tangent_x = -math_sin(state.current_angle) * direction
            local tangent_y = math_cos(state.current_angle) * direction
            local inward_x = -math_cos(state.current_angle)
            local inward_y = -math_sin(state.current_angle)

            local launch_x = tangent_x * 0.6 + inward_x * 0.8
            local launch_y = tangent_y * 0.6 + inward_y * 0.8
            local norm = math_vec_normalize(launch_x, launch_y)

            local launch_vx = norm.x * state.speed * 1.6
            local launch_vy = norm.y * state.speed * 1.6

            modify_instance(p_id, "xspeed", "=", launch_vx)
            modify_instance(p_id, "yspeed", "=", launch_vy)
            spawn_aura(tx, ty, p_id, 1.0)
        end
    end
end

function run_physics(s, r_mult, s1_s, s1_e, s2_s, s2_e, dir, cost)
    calculate_xtreme_dash_lua(s.p_id, s.p_x, s.p_y, s.arena_x, s.arena_y, s.arena_size, s.p_hsp, s.p_vsp, r_mult, s1_s, s1_e, s2_s, s2_e, dir, cost)
    if s.opponents then
        for i = 1, #s.opponents do
            local opp = s.opponents[i]
            calculate_xtreme_dash_lua(opp.id, opp.x, opp.y, s.arena_x, s.arena_y, s.arena_size, opp.hsp, opp.vsp, r_mult, s1_s, s1_e, s2_s, s2_e, dir, cost)
        end
    end
end

--How to register with Stadium lib to enter the gimmick pool
-- set local gimmick = register_arena_gimmick("Name of your gimmick")

local g1 = register_arena_gimmick("X-Rail: Standard")
local g2 = register_arena_gimmick("X-Rail: Inner")
local g3 = register_arena_gimmick("X-Rail: Full Loop")
local g4 = register_arena_gimmick("X-Rail: Sneak Attack")
local g5 = register_arena_gimmick("X-Rail: Lyre")

local LYRE_R_LAUNCH = 75.0
local LYRE_L_LAUNCH = 105.0

subscribe("on_register_gimmicks", function(data)
    if add_to_gimmick_pool then
        --To calculate weights of gimmicks in the gimmick pool use add_to_gimmick_pool(gimmick_var, weight)
        add_to_gimmick_pool(g1, 20.0) --20% chance
        add_to_gimmick_pool(g2, 20.0)
        add_to_gimmick_pool(g3, 0.0)
        add_to_gimmick_pool(g4, 20.0)
        add_to_gimmick_pool(g5, 20.0)
        -- If total gimmick % < 100 vanilla stadiums will be added to the pool
    end
end)


-- handles drawing rails
subscribe("stadium_draw", function(json)
    local s = parse_json(json)
    local color_cyan = 16769024 
    local color_grey = 4210752
    local tooth = s.arena_size * 0.012

    if s.gimmick_id == g1 then
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.46, tooth, 20, 160, color_grey, color_cyan)
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.46, tooth, 200, 340, color_grey, color_cyan)
    elseif s.gimmick_id == g2 then
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.30, tooth, 20, 160, color_grey, color_cyan)
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.30, tooth, 200, 340, color_grey, color_cyan)
    elseif s.gimmick_id == g3 then
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.46, tooth, 0, 360, color_grey, color_cyan)
    elseif s.gimmick_id == g4 then
        draw_rail_with_hook(s.arena_x, s.arena_y, s.arena_size, 0.46, 0.30, 15, 165, 30, false, color_grey, color_cyan)
        draw_rail_with_hook(s.arena_x, s.arena_y, s.arena_size, 0.46, 0.30, 195, 345, 30, false, color_grey, color_cyan)
    elseif s.gimmick_id == g5 then
        draw_rail_with_hook(s.arena_x, s.arena_y, s.arena_size, 0.46, 0.30, LYRE_L_LAUNCH, 180, 25, true, color_grey, color_cyan) 
        draw_rail_sector(s.arena_x, s.arena_y, s.arena_size * 0.46, tooth, 180, 360, color_grey, color_cyan)             
        draw_rail_with_hook(s.arena_x, s.arena_y, s.arena_size, 0.46, 0.30, 0, LYRE_R_LAUNCH, 25, false, color_grey, color_cyan)   
    end
end)


--Rail physics
subscribe("on_fight_update", function(json)
    local s = parse_json(json)

    if s.gimmick_id == g1 then
        run_physics(s, 0.46, 20.0, 160.0, 200.0, 340.0, -1.0, 4.0)
    elseif s.gimmick_id == g2 then
        run_physics(s, 0.30, 20.0, 160.0, 200.0, 340.0, 1.0, 7.0)
    elseif s.gimmick_id == g3 then
        run_physics(s, 0.46, 0.0, 360.0, 0.0, 0.0, -1.0, 2.0)
    elseif s.gimmick_id == g4 then
        run_physics(s, 0.42, 15.0, 165.0, 195.0, 345.0, -1.0, 6.0)
    elseif s.gimmick_id == g5 then
        run_physics(s, 0.44, 0.0, LYRE_R_LAUNCH, LYRE_L_LAUNCH, 360.0, -1.0, 5.0)
    end
end)

