-- A grappling hook for a whole scene with fast movement. Look at something solid and press the button: a rope pulls the player there, and they keep its speed.
-- Jump or crouch lets go earlier. A small mark in the middle shows when something is in reach.
-- Settings in player.data: grapple_button ("secondary", or the name of another action), grapple_range (32 m), grapple_speed (24 m/s), grapple_rest (1.5 s until the next one), grapple_cost (0 bars of stamina).
local LINKS, LONG = 32, 1.2
local links, hook, since, shown, mark = {}, nil, 100, 0, false

-- The rope is made of links that are there from the start, so that a throw costs next to nothing.
for i = 1, LINKS do
    links[i] = spawn { name = "Rope", shape = "box", material = "steel", tint = "#2a2f38", position = player.position, size = vec(0.035, 0.035, LONG), solid = false, visible = false }
end

local function rope(from, to)
    local way = to - from
    local long = vector.magnitude(way)
    local need = math.min(LINKS, math.ceil(long / LONG))
    if need > 0 then
        local flat = math.sqrt(way.x ^ 2 + way.z ^ 2)
        local turn = vec(-math.deg(math.atan2(way.y, flat)), math.deg(math.atan2(way.x, way.z)), 0)
        for i = 1, need do
            links[i].visible, links[i].rotation = true, turn
            links[i].position = from + way * ((i - 0.5) / need)
        end
    end
    for i = need + 1, shown do links[i].visible = false end
    shown = need
end

-- What the middle of the view points at, from the player on.
local function aim(range)
    local eye, way = camera.position, camera.direction
    local chest = player.position + vec(0, 1.2, 0)
    local near = math.max(0, vector.dot(chest - eye, way)) + 0.6
    local hit = raycast(eye + way * near, way, range)
    if not hit or hit.object == player or vector.magnitude(hit.position - chest) < 4 then return nil end
    -- Nothing may stand between the player and the place.
    local straight = hit.position - chest
    local long = vector.magnitude(straight)
    local other = raycast(chest + straight * (0.7 / long), straight, long - 1.2)
    if other and other.object ~= player then return nil end
    return hit.position + hit.normal * 0.5
end

function update(dt)
    local set = player.data
    since += dt
    if player.action == "grapple" and hook then
        rope(player.position + vec(0, 1.5, 0), hook)
        return
    end
    if hook then
        hook, since = nil, 0
        rope(player.position, player.position)
    end
    local to = if since >= (set.grapple_rest or 1.5) and player.stamina >= (set.grapple_cost or 0) then aim(set.grapple_range or 32) else nil
    if (to ~= nil) ~= mark then
        mark = to ~= nil
        text("grapple", if mark then "+" else nil, { x = 0.5, y = 0.5, size = 30 })
    end
    if to and input.pressed(set.grapple_button or "secondary") and player:grapple(to, set.grapple_speed or 24) then
        hook = to
        player.stamina -= set.grapple_cost or 0
        sound("whoosh", { volume = 0.5, pitch = 1.5 })
        sound("hit/metal", { at = to, volume = 0.6, pitch = 1.4 })
        text("grapple")
        mark = false
    end
end
