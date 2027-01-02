-- A champion seen from above and played with the mouse: the camera, the pointer, and what the keys do. For a match whose `view` is "above" (the change `lanes` with "layout": "classic").
-- Put it on one object without a shape, in a scene whose player has the kind "none" and a `body` with the script champion. It only gives orders: send("order", ..) is explained in champion.
-- Settings in data: distance (19 m from the ground), nearest (11) and furthest (27) for the wheel, tilt (56 degrees, 90 looks straight down), free (true: the camera doesn't follow at first),
-- edge (true: the view moves when the mouse is at the edge of the window), pan (28 m/s), hints (true: tells the keys at the start), marks (true: rings that show how far abilities reach).
-- Actions: order, attack_move, stop, ability_1 to ability_4 (hold to aim, let go to cast), learn, recall, center, follow, market, and the wheel. The arrow keys move the view.
local set = self.data
local function option(name, usual) return if set[name] == nil then usual else set[name] end
local tilt = math.rad(set.tilt or 56)
local zoom, nearest, furthest = set.distance or 19, set.nearest or 11, set.furthest or 27
local free = set.free == true
local focus, shown_zoom = nil, zoom
local aiming, marks = nil, {}
local steer_at, dragging, over = 0, false, false
local hover, ring, ring_on = nil, nil, nil
local sticks = false

local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, -1)
end
local function flat(v) return vec(v.x, 0, v.z) end
local function mine()
    local field, body = player.data.field, player.body
    return field and body and field.all[body.id], field and field.all
end
local function place(o) return o.at or o.who.feet end
local function ground(x, z, y)
    return (if land then land.height(x, z) else nil) or y
end

-- Where the mouse is on the ground. Walls and trees don't count, as what is meant lies between them.
local function below(u)
    local eye, way = input.pointer()
    if input.gamepad() and input.amount("look_left") + input.amount("look_right") + input.amount("look_up") + input.amount("look_down") < 0.2 then
        -- Without the right stick it is a place ahead of the champion.
        local turn = math.rad(u.who.rotation.y)
        return u.at + vec(math.sin(turn), 0, math.cos(turn)) * 5, eye, way
    end
    if way.y > -0.05 then return u.at, eye, way end
    local at = eye + way * ((u.at.y - eye.y) / way.y)
    return vec(at.x, ground(at.x, at.z, u.at.y), at.z), eye, way
end
-- Who the mouse is on. What is close to it counts too, so that nobody has to hit a small figure exactly.
local function foe_at(u, all, eye, way, room)
    local best, most = nil, 1
    for id, o in all do
        if o.team ~= u.team and not o.hidden and not o.unseen and (o.health or 1) > 0 then
            local to = place(o) + vec(0, (o.tall or 1.7) * 0.45, 0) - eye
            local off = vector.magnitude(to - way * vector.dot(to, way)) / (math.max(o.wide or 0.5, (o.tall or 1.7) * 0.4) + room)
            if off < most then best, most = id, off end
        end
    end
    return best
end
local function order(u, o)
    o.object = u.who.id
    send("order", o)
end

-- RINGS AND LINES that show where an ability goes.
local function wipe()
    for _, m in marks do
        if m.stop then m:stop() else m:destroy() end
    end
    marks, aiming = {}, nil
end
local function aim(u, n)
    wipe()
    aiming = n
    local a = u.abilities[n]
    if option("marks", true) then
        marks.ring = effect("range-ring", u.who, { size = a.range, color = a.color, sound = false })
        if a.does == "blast" or a.does == "zone" then
            marks.spot = effect("spell-mark", u.at, { size = (a.radius or 4) / 1.6, color = a.color, sound = false })
        else
            marks.line = spawn{ name = "Aim", shape = "box", material = "glowing", tint = a.color, glow = 0.35, size = vec(math.max((a.size or 0.34) * 0.5, 0.12), 0.03, a.range), position = u.at - vec(0, 4, 0), solid = false }
        end
    end
end
local function show_aim(u, to)
    local a = u.abilities[aiming]
    local way = flat(to - u.at)
    local long = math.min(vector.magnitude(way), a.range)
    way = unit(way)
    if marks.spot then
        local at = u.at + way * long
        marks.spot:move_to(vec(at.x, ground(at.x, at.z, u.at.y) + 0.05, at.z))
    elseif marks.line then
        local at = u.at + way * a.range * 0.5
        marks.line.position = vec(at.x, u.at.y + 0.12, at.z)
        marks.line.rotation = vec(0, math.deg(math.atan2(way.x, way.z)), 0)
    end
end

local function learn(u, n) send("learn", { object = u.who.id, n = n }) end
local function press(u, n, to)
    local a = u.abilities[n]
    if not a then return end
    if input.down("learn") or u.ranks[n] == 0 then return learn(u, n) end
    if u.hidden or u.ready[n] > time() or u.mana < (a.cost or 0) then return sound("cancel", { volume = 0.4 }) end
    if a.does == "shield" or a.does == "heal" then
        order(u, { kind = "cast", n = n, to = u.at })
    else
        aim(u, n)
    end
end

-- Somewhere on the small map, as a place in the world.
local function from_map(under)
    local c = player.data.lanes.corners
    return if c then vec(c[1] + under.x * c[3], 0, c[2] + under.y * c[3]) else nil
end

local function hand(u, all)
    local to, eye, way = below(u)
    local under = menu.under()
    over = under ~= nil
    local map = under and under.id == "map" and from_map(under)
    hover = if over then nil else foe_at(u, all, eye, way, 0.35)

    if input.pressed("primary") then
        if map then
            dragging = true
        elseif under and under.index and string.sub(under.id, 1, 5) == "skill" then
            learn(u, under.index)
        elseif under and string.sub(under.id, 1, 4) == "shop" then
            send("open_market")
        elseif aiming then
            wipe()
        end
    end
    if dragging then
        if input.down("primary") then
            if map then focus, free = map, true end
        else
            dragging = false
        end
    end

    if input.pressed("order") and (map or not over) then
        wipe()
        if map then
            order(u, { kind = "move", to = vec(map.x, ground(map.x, map.z, u.at.y), map.z) })
        elseif hover then
            order(u, { kind = "attack", target = hover })
            effect("click-mark", place(all[hover]) + vec(0, 0.1, 0), { color = "#ff6a50", size = 1.3, sound = false })
        else
            order(u, { kind = "move", to = to })
            effect("click-mark", to + vec(0, 0.1, 0), { color = "#8dff7a", sound = false })
        end
        steer_at = time() + 0.25
    elseif input.down("order") and time() > steer_at and not over and not hover then
        -- Held down, the champion goes after the mouse.
        steer_at = time() + 0.1
        order(u, { kind = "move", to = to })
    end
    if input.pressed("attack_move") and not over then
        wipe()
        order(u, if hover then { kind = "attack", target = hover } else { kind = "attack_move", to = to })
        effect("click-mark", to + vec(0, 0.1, 0), { color = "#ff6a50", sound = false })
    end
    if input.pressed("stop") then order(u, { kind = "stop" }) end
    if input.pressed("recall") then order(u, { kind = "recall" }) end
    for i in u.abilities do
        if input.pressed(`ability_{i}`) then press(u, i, to) end
    end
    if aiming then
        if u.hidden then
            wipe()
        elseif input.down(`ability_{aiming}`) then
            show_aim(u, to)
        else
            order(u, { kind = "cast", n = aiming, to = if hover then place(all[hover]) else to })
            wipe()
        end
    end

    -- The left stick walks.
    local x, y = input.amount("pad_ls_right") - input.amount("pad_ls_left"), input.amount("pad_ls_down") - input.amount("pad_ls_up")
    if x * x + y * y > 0.1 then
        if time() > steer_at then
            steer_at, sticks = time() + 0.1, true
            order(u, { kind = "move", to = u.at + unit(vec(x, 0, y)) * 2.5 })
        end
    elseif sticks then
        sticks = false
        order(u, { kind = "stop" })
    end
end

local function look(u, dt)
    if input.pressed("wheel_up") then zoom = math.max(nearest, zoom * 0.9) end
    if input.pressed("wheel_down") then zoom = math.min(furthest, zoom / 0.9) end
    if input.pressed("follow") then
        free = not free
        send("say", { words = if free then "The camera stays. Move it at the edges" else "The camera follows you", seconds = 1.6 })
    end
    local x, y = input.mouse()
    local px = input.amount("move_right") - input.amount("move_left")
    local pz = input.amount("move_back") - input.amount("move_forward")
    if sticks then px, pz = 0, 0 end
    if px ~= 0 or pz ~= 0 then free = true end
    if free and option("edge", true) and not input.gamepad() then
        px += if x < 0.006 then -1 elseif x > 0.994 then 1 else 0
        pz += if y < 0.01 then -1 elseif y > 0.99 then 1 else 0
    end
    local want
    if not free or input.down("center") then
        -- A little towards the mouse, to see more of where one is going.
        want = u.at + vec((x - 0.5) * 3, 0, (y - 0.5) * 2.4)
        focus = if focus then focus + (want - focus) * (1 - math.exp(-dt * 10)) else want
    elseif px ~= 0 or pz ~= 0 then
        focus += vec(px, 0, pz) * (set.pan or 28) * (zoom / 19) * dt
    end
    local c = player.data.lanes and player.data.lanes.corners
    if c then focus = vec(math.clamp(focus.x, c[1] + 4, c[1] + c[3] - 4), focus.y, math.clamp(focus.z, c[2] + 4, c[2] + c[3] - 4)) end
    shown_zoom += (zoom - shown_zoom) * (1 - math.exp(-dt * 9))
    local at = vec(focus.x, 0, focus.z)
    camera.set(at + vec(0, math.sin(tilt), math.cos(tilt)) * shown_zoom, at)
end

function start()
    local u = mine()
    if not u then return print("above: the scene's player needs a body with the script champion") end
    focus = u.who.feet
    look(u, 1)
    input.keep_mouse(option("edge", true))
    every(0.3, function()
        -- What the camera shows, for the small map and the bars.
        local M = player.data.lanes
        if not M then return end
        local _, _, wide = input.mouse()
        local eye, f = camera.position, camera.direction
        local right, tall = vec(1, 0, 0), math.tan(math.rad(camera.fov) * 0.5)
        local up = vec(0, -f.z, f.y)
        local c = {}
        for i, k in { { -1, 1 }, { 1, 1 }, { 1, -1 }, { -1, -1 }, { -1, 1 } } do
            local way = f + right * (k[1] * tall * math.max(wide, 0.5)) + up * (k[2] * tall)
            local p = eye + way * (eye.y / math.max(-way.y, 0.1))
            c[i] = { p.x, p.z }
        end
        M.frame, M.look = c, focus
    end)
    if option("hints", true) then
        local function key(name) return input.label(name) end
        local words = {
            `{key("order")}: walk, or attack what you click on`,
            `{key("ability_1")} {key("ability_2")} {key("ability_3")} {key("ability_4")}: your abilities. Hold one to aim, let go to cast`,
            "Only the last blow on a troop brings its money",
            `{key("recall")} takes you home, where {key("market")} opens the shop. {key("follow")} lets the camera go`,
        }
        for i, w in words do after(1.5 + (i - 1) * 6, function() send("say", { words = w, seconds = 5 }) end) end
    end
end

function update(dt)
    local u, all = mine()
    if not u then return end
    look(u, dt)
    if player.data.lanes and player.data.lanes.over then
        input.keep_mouse(false)
        return wipe()
    end
    hand(u, all)
    -- A red ring around whoever a click would attack.
    local o = hover and all[hover]
    if o then
        if ring_on ~= hover then
            if ring then ring:stop() end
            ring, ring_on = effect("range-ring", place(o), { size = (o.wide or 0.5) + 0.35, color = "#ff5a40", sound = false }), hover
        end
        ring:move_to(place(o) + vec(0, 0.06, 0))
    elseif ring then
        ring, ring_on = ring:stop(), nil
    end
end

function loaded() wipe() end
