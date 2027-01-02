-- Creatures that guard a place between the lanes and belong to nobody. They fight back when somebody hurts them, and come again after a while.
-- Put it on a figure, such as the block gutter-golem. Settings in data: name, health (420), damage (20), rest (1.4 s), reach (3 m), speed (3.4 m/s),
-- worth (70), again (70 seconds until it is back, 0 for never), first (seconds until it first comes, 0), throws (true: hurls stones 15 m far).
-- giant: true makes it the great one: whoever beats it makes the troops of their side stronger for a while. Needs the script lanes in the scene.
local set = self.data
local giant = set.giant == true
local field = player.data.field or { all = {}, turns = {}, left = 0 }
player.data.field = field
local all = field.all
local home, size = self.position, self.size
local damage, rest, speed = set.damage or (if giant then 42 else 20), set.rest or (if giant then 1.8 else 1.4), set.speed or 3.4
local reach = set.reach or size.z * 0.5 + 1.6
local throws = if set.throws == nil then giant else set.throws
local u = { who = self, kind = if giant then "giant" else "camp", team = "wild", name = set.name or (if giant then "the boiler giant" else "a golem"), at = home - vec(0, size.y * 0.5, 0), tall = size.y, wide = math.min(size.x, size.z) * 0.4 }
u.max = set.health or (if giant then 2600 else 420)
u.health = u.max
local base = u.at
local target, ready, blow, back_at, turn, calm_at = nil, 0, 0, 0, math.rad(self.rotation.y), 0
local yaw = turn
-- Creatures with animations walk by themselves, and play those that are called Smash, Hurl, Hurt and Defeat.
local plays, alive = {}, false
for _, n in self.animations do plays[n], alive = true, true end
local flinched, going = 0, false
local function play(name, how)
    if plays[name] then self:animate(name, how) end
    return plays[name] == true
end

local function hide(on)
    u.hidden = on
    self.visible, self.solid = not on, not on
    all[self.id] = if on then nil else u
end

on("hit", function(h)
    if h.object ~= self.id or u.hidden then return end
    u.health -= h.damage
    target, calm_at = h.who or target, time() + 6
    local by = h.who and all[h.who]
    if by then by.seen_hit = self.id end
    if u.health > 0 and h.damage > 8 and time() > flinched + 1.2 and time() > blow then
        flinched = time()
        play("Hurt")
    end
    if u.health <= 0 then
        u.hidden, self.solid = true, false
        all[self.id] = nil
        if play("Defeat", { hold = true }) then
            going = true
            after(2.2, function()
                if going then hide(true) end
                going = false
            end)
        else
            hide(true)
        end
        effect(if giant then "explosion" else "small-blast", u.at + vec(0, size.y * 0.5, 0), { size = if giant then 1.8 else 1 })
        send("fallen", { id = self.id, name = u.name, kind = u.kind, team = "wild", at = u.at, by = h.who, worth = set.worth or (if giant then 260 else 70), shared = giant })
        target = nil
        back_at = if set.again == 0 then math.huge else time() + (set.again or (if giant then 150 else 70))
    end
end)

function start()
    if (set.first or 0) > 0 then
        hide(true)
        back_at = time() + set.first
    else
        all[self.id] = u
    end
end

local count = 0
function update(dt)
    count += 1
    if u.hidden then
        if time() > back_at then
            u.health, u.at, yaw = u.max, base, turn
            self:move_to(home)
            going = false
            if alive then self:rest() end
            hide(false)
            local circle = effect("magic-circle", base, { size = if giant then 2 else 1 })
            after(1.5, function() circle:stop() end)
            if giant then send("tell", { words = string.upper(string.sub(u.name, 1, 1)) .. string.sub(u.name, 2) .. " is awake", color = "#ffcf6a" }) end
        end
        return
    end
    local eye = camera.position - u.at
    if not target and eye.x * eye.x + eye.z * eye.z > 2500 then return end
    local foe = target and all[target]
    local goal, moving = nil, false
    if foe and not foe.hidden and time() < calm_at + 3 then
        local at = foe.at or foe.who.feet
        local to = vec(at.x - u.at.x, 0, at.z - u.at.z)
        local gap = vector.magnitude(to) - (foe.wide or 0.5)
        if vector.magnitude(at - base) > 18 then
            target = nil
        elseif gap > reach and not (throws and gap < 15) then
            goal = at
        elseif time() > ready then
            ready, blow = time() + rest, time() + (if alive then 0.9 else 0.35)
            local who, from = target, u.at
            if gap > reach then
                local function hurl()
                    local M = player.data.lanes
                    if M and not u.hidden then table.insert(M.shots, { at = u.at + vec(0, size.y * 0.7, 0), speed = 20, to = who, team = "wild", who = self.id, damage = damage * 0.7, size = 0.4, color = "#ffb060", big = true }) end
                end
                if play("Hurl") then after(0.42, hurl) else hurl() end
            else
                after(if play("Smash") then 0.54 else 0.25, function()
                    -- Whoever got out of the way in time is not hit.
                    local foe = all[who]
                    if u.hidden or not foe or foe.hidden then return end
                    local now = foe.at or foe.who.feet
                    if vector.magnitude(vec(now.x - u.at.x, 0, now.z - u.at.z)) - (foe.wide or 0.5) > reach + 1 then return end
                    send("hit", { object = who, damage = damage, from = from, by = "wild", who = self.id, push = vector.normalize(to + vec(0, 0.01, 0)) * 5 })
                    sound("punch", { at = u.at, pitch = if giant then 0.5 else 0.8 })
                    if giant then effect("shockwave", u.at, { size = 0.6 }) end
                end)
            end
        end
        yaw = math.atan2(to.x, to.z)
    else
        target = nil
        if vector.magnitude(base - u.at) > 0.3 then goal = base end
        if u.health < u.max and time() > calm_at + 2 then u.health = math.min(u.max, u.health + u.max * 0.15 * dt) end
    end
    if goal then
        local to = vec(goal.x - u.at.x, 0, goal.z - u.at.z)
        local long = vector.magnitude(to)
        if long > 0.05 then
            to /= long
            -- Never through a wall.
            if count % 12 == 0 then u.stuck = raycast(u.at + vec(0, 1, 0), to, u.wide + 0.8) ~= nil and not foe end
            if not u.stuck then
                u.at += to * math.min(speed * dt, long)
                moving = true
            end
            yaw = math.atan2(to.x, to.z)
        end
    elseif not target then
        yaw = turn
    end
    local now = math.rad(self.rotation.y)
    now += ((yaw - now + 3.14159) % 6.28318 - 3.14159) * math.min(dt * 6, 1)
    if alive then
        self.position = u.at + vec(0, size.y * 0.5, 0)
        self.rotation = vec(0, math.deg(now), 0)
        return
    end
    local swing = math.clamp((blow - time()) / 0.35, 0, 1)
    local step = if moving then math.sin(time() * 9) else 0
    self.position = u.at + vec(0, size.y * 0.5 + math.abs(step) * 0.08 + math.sin(time() * 1.8 + self.id) * 0.02, 0)
    self.rotation = vec(math.sin(swing * 3.14) * 16, math.deg(now), step * 4)
end

function saving() return { health = u.health, hidden = u.hidden, at = u.at, back_at = back_at } end
function loaded(s)
    field = player.data.field
    all = field.all
    if s then
        u.health, u.at, back_at, target = s.health, s.at, s.back_at, nil
        hide(s.hidden or false)
    end
end
