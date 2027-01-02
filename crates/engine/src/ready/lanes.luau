-- The heart of a game with lanes: troops walk along them in waves and fight, shots fly, money is handed out, and a side wins when the other's core falls.
-- Put it on one object without a shape. The scripts tower, champion, camp, boon and market need it. The change `lanes` sets all of it up.
-- Settings in data: lanes, a list of {name, color, points = [[x,y,z], ...]} from the player's base to the other one, and wide (how far troops spread, 4 m).
-- wave: seconds between two waves (28), first: seconds until the first one (8), size: how big waves are (1), grows: how much stronger troops get a minute (0.1).
-- troops: {runner, bruiser, mender}, each with any of health, damage, rest, reach, speed, worth. sends: which sides send troops (["player", "enemy"]).
-- teams: {player = {name, color}, enemy = {name, color}}. income: money a second for every champion (1.6). limit: minutes after which the better side wins (none).
-- boldness: how eager the champions of the computer are to attack others in a match seen from above, from 0 to 1 (0.35).
-- crumble: minutes after which towers take more harm with each minute, so that a match comes to an end (9).
-- view = "above": a match seen from above and played with the mouse, as in the oldest games of this kind. Everybody then walks by orders (see champion), troops follow the land,
-- and bars stand over everybody. It needs the scripts above (the camera and the mouse) and mind (the champions of the computer) in the scene.
-- rewards: "shared" (friends nearby get their part) or "last_hit" (only the last blow brings money, and everybody nearby experience). sight: how far each side sees (m, 0 for everything).
-- corners = [x, z, size]: the part of the world on the small map. bushes = [[x, z, radius], ..]: who stands in one can't be seen from outside.
-- river and ways: lines for the small map, lists of [x, z].
-- A troop looks like the hidden object "Troop KIND player" or "Troop KIND enemy" in the scene. Change their models to change all troops.
-- Troops with animations walk by themselves, and play those that are called Shoot, Strike, Mend, Hurt and Defeat. Others glide and lean.
-- Messages: "wave", "fallen" {id, name, kind, team, at, by, worth}, "tower_down", "match_over" {won, team}. send("surrender", team) ends it. player.data.lanes holds the state.
local set = self.data
local KINDS = {
    runner = { health = 105, damage = 7, rest = 1.15, reach = 12, speed = 3.7, worth = 24, tall = 1.7, wide = 0.55, shoots = true },
    bruiser = { health = 260, damage = 17, rest = 1.3, reach = 2.3, speed = 3.7, worth = 38, tall = 2.1, wide = 0.8 },
    mender = { health = 85, damage = 4, rest = 1.6, reach = 11, speed = 3.7, worth = 32, tall = 1.8, wide = 0.55, shoots = true, heals = 14 },
}
local ORDER = { "bruiser", "runner", "mender" }
for name, own in set.troops or {} do
    if KINDS[name] then
        for k, v in own do KINDS[name][k] = v end
    end
end
local COLORS = { player = "#ff9a3c", enemy = "#36f0c0" }
local TEAMS = { "player", "enemy" }
local wide = set.wide or 4
local every_wave, grows = set.wave or 28, set.grows or 0.1
local income, limit = set.income or 1.6, set.limit
local crumble = set.crumble or 9
local quiet = false                     -- while a cutscene plays

-- Everything that fights stands in `all` by its id, and the state of the match is kept in `M`. Both go into saved games.
local field = player.data.field or { all = {}, turns = {}, left = 0 }
player.data.field = field
local all = field.all
local M = player.data.lanes
if not M then
    M = { time = 0, wave = 0, next = set.first or 8, troops = {}, free = {}, shots = {}, balls = {}, feed = {}, sides = {}, names = {} }
    player.data.lanes = M
end
M.crumble = crumble
M.boldness = set.boldness or 0.35
M.view, M.bushes = set.view, set.bushes or {}
local above = set.view == "above"
local last_hit = set.rewards == "last_hit"
local ground = land and land.height
for _, team in TEAMS do
    local own = (set.teams or {})[team] or {}
    M.sides[team] = M.sides[team] or { kills = 0, towers = 0, lost = 0, strong = 0, strong_until = 0 }
    M.sides[team].name = own.name or (if team == "player" then "Copper" else "Mint")
    M.sides[team].color = own.color or COLORS[team]
end

local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, 1)
end
local function clock(s) return string.format("%d:%02d", s // 60, s % 60) end
local function place(u) return u.at or u.who.feet end

-- LANES: every place on one is how far along it is, and how far to the side.
local lanes = {}
for i, l in set.lanes or {} do
    local way = { length = 0, parts = {}, name = l.name or `Lane {i}`, color = l.color or "#ffd27a" }
    for k = 1, #l.points - 1 do
        local a, b = vec(table.unpack(l.points[k])), vec(table.unpack(l.points[k + 1]))
        local long = vector.magnitude(b - a)
        if long > 0.01 then
            local ahead = (b - a) / long
            local flat = unit(vec(ahead.x, 0, ahead.z))
            table.insert(way.parts, { a = a, ahead = ahead, side = vec(-flat.z, 0, flat.x), from = way.length, long = long })
            way.length += long
        end
    end
    lanes[i] = way
end
M.ways = lanes
local function spot(lane, s, side)
    local parts = lanes[lane].parts
    local p = parts[#parts]
    for _, q in parts do
        if s < q.from + q.long then p = q break end
    end
    return p.a + p.ahead * (s - p.from) + p.side * side, p
end
local function along(lane, at)
    local best, s, side = math.huge, 0, 0
    for _, p in lanes[lane].parts do
        local to = at - p.a
        local t = math.clamp(vector.dot(to, p.ahead), 0, p.long)
        local off = vector.magnitude(to - p.ahead * t)
        if off < best then best, s, side = off, p.from + t, vector.dot(to, p.side) end
    end
    return s, side, best
end

-- MONEY: whoever lands the last blow gets all of it, and friends nearby a good part.
local function tell(words, color)
    table.insert(M.feed, 1, { words = words, color = color, till = M.time + 7 })
    while #M.feed > 4 do table.remove(M.feed) end
    M.feed_new = true
end
local function earn(id, much, xp)
    if all[id] and (much > 0 or xp) then send("earn", { object = id, amount = much, xp = xp }) end
end
local function reward(f)
    local team = if f.team == "player" then "enemy" else "player"
    local by = all[f.by or -1]
    local near = 0
    if last_hit then
        for _, u in all do
            if u.kind == "champion" and u.team ~= f.team and (u.health or 0) > 0 and vector.magnitude(place(u) - f.at) < 17 then near += 1 end
        end
    end
    for id, u in all do
        if u.kind == "champion" and u.team ~= f.team then
            local share = 0
            if id == f.by then
                share = 1
            elseif (f.helpers or {})[id] then
                share = 0.6
            elseif (u.health or 0) > 0 and vector.magnitude(place(u) - f.at) < 24 then
                share = 0.5
            end
            if f.shared then share = math.max(share, 1) end
            if last_hit then
                -- Everybody nearby learns from it, alone more than together. The money is for the last blow, and a part for those who helped with a champion.
                local learns = if f.shared then 0.6 elseif share > 0 and (share < 1 or vector.magnitude(place(u) - f.at) < 17) then (1 + 0.25 * (near - 1)) / math.max(near, 1) else 0
                if share < 1 and (f.kind ~= "champion" or share < 0.6) then share = 0 end
                earn(id, math.floor(f.worth * share + 0.5), f.worth * learns)
            else
                earn(id, math.floor(f.worth * share + 0.5))
            end
        end
    end
    if f.kind == "champion" then
        M.sides[team].kills += 1
        if by and by.kind == "champion" then
            by.kills = (by.kills or 0) + 1
            tell(`{by.name} took down {f.name}`, M.sides[team].color)
        else
            tell(`{f.name} was taken down`, M.sides[team].color)
        end
        for id in f.helpers or {} do
            if id ~= f.by and all[id] then all[id].helped = (all[id].helped or 0) + 1 end
        end
    end
end

local function finish(team, why)
    if M.over then return end
    M.over, M.why = team, why
    for _, t in M.troops do t.done = true end
    send("match_over", { won = team == "player", team = team, name = M.sides[team].name, time = M.time })
    sound(if team == "player" then "win" else "lose")
    after(2.2, function()
        local rows = {}
        for _, u in all do
            if u.kind == "champion" then
                table.insert(rows, { name = u.name, team = M.sides[u.team].name, color = M.sides[u.team].color, kills = u.kills or 0, deaths = u.deaths or 0, helped = u.helped or 0, money = math.floor(u.total or 0) })
            end
        end
        table.sort(rows, function(a, b) return if a.team == b.team then a.money > b.money else a.team < b.team end)
        menu.show("lanes-over", { won = team == "player", result = if team == "player" then "Victory" else "Defeat", winner = `{M.sides[team].name} wins`, took = clock(M.time), rows = rows })
    end)
end

on("fallen", function(f)
    reward(f)
    if f.kind == "tower" or f.kind == "core" then
        local team = if f.team == "player" then "enemy" else "player"
        M.sides[team].towers += 1
        M.sides[f.team].lost += 1
        tell(`{M.sides[f.team].name} lost {f.name}`, M.sides[team].color)
        send("tower_down", f)
        if f.kind == "core" then finish(team, "core") end
    elseif f.kind == "giant" and f.by and all[f.by] then
        -- Whoever beats the great one makes the whole side stronger for a while.
        local side = M.sides[all[f.by].team]
        side.strong, side.strong_until = 0.5, M.time + 75
        tell(`{side.name} beat {f.name}: troops are stronger`, side.color)
        send("giant_down", all[f.by].team)
    end
end)
on("surrender", function(team) finish(if team == "enemy" then "player" else "enemy", "gave up") end)
on("tell", function(t) tell(t.words, t.color or "#ffffff") end)

-- SHOTS: any script adds one to M.shots: {at, way, speed, left (m), team, who, damage, size, color, to (id, flies after it),
-- radius (bursts), wait (seconds before it does anything), unseen, slow, stun, pull, push, effect}. Spheres are made once and used again.
local function spare(s)
    if s.ball and s.ball.exists then
        s.ball:move_to(vec(s.at.x, s.floor or s.at.y, s.at.z) - vec(0, 5, 0))
        table.insert(M.balls[s.key], s.ball)
    end
    s.ball = nil
    if s.tail then s.tail = s.tail:stop() end
end
local hurt_troop
-- What a champion has dealt in one go, for the number beside the middle of the view.
local function dealt(who, much)
    local by = all[who or -1]
    if by and by.you then
        if time() > (by.dealt_at or 0) + 0.9 then by.dealt = 0 end
        by.dealt, by.dealt_at = (by.dealt or 0) + much, time()
    end
end
local function strike(s, id, u, share)
    if u.kind ~= "tower" and u.kind ~= "core" then dealt(s.who, s.damage * share) end
    if u.kind == "troop" then
        hurt_troop(u, s.damage * share * (s.troops or 1), s.who, s)
    else
        send("hit", { object = id, damage = s.damage * share * (if u.kind == "tower" or u.kind == "core" then s.towers or 1 else 1), from = s.from, by = s.team, who = s.who, slow = s.slow, stun = s.stun, pull = s.pull, push = s.push })
    end
end
local function land(s, id)
    local at = s.at
    if s.radius then
        effect(s.effect or "small-blast", at, { size = math.clamp(s.radius / 4, 0.4, 1.7), color = s.color })
        for other, u in all do
            if u.team ~= s.team and not u.hidden and (u.health or 1) > 0 then
                local gap = vector.magnitude(place(u) + vec(0, (u.tall or 1.7) * 0.5, 0) - at) - (u.wide or 0.5)
                if gap < s.radius then strike(s, other, u, 1) end
            end
        end
    else
        if s.effect then effect(s.effect, at, { size = 0.6, color = s.color }) elseif s.big then burst(at - (s.way or vec(0, 0, 0)) * 0.15, { count = 5, speed = 2.6, size = 0.035, color = s.color }) end
        if id and all[id] then strike(s, id, all[id], 1) end
    end
end
-- Shots are streaks that point to where they fly, and things that burst are round.
local function along_way(way) return vec(-math.deg(math.asin(math.clamp(way.y, -1, 1))), math.deg(math.atan2(way.x, way.z)), 0) end
local function fly(dt)
    local shots = M.shots
    for i = #shots, 1, -1 do
        local s = shots[i]
        if s.wait and s.wait > 0 then
            s.wait -= dt
            continue
        end
        if s.unseen then
            land(s, s.to)
            shots[i] = shots[#shots]
            shots[#shots] = nil
            continue
        end
        if not s.ball then
            local w = s.size or 0.2
            local long = if s.radius or s.pull then w else math.clamp(s.speed * 0.022, w * 2, 1.5)
            s.key = `{s.color or "#ffd27a"} {w} {long}`
            M.balls[s.key] = M.balls[s.key] or {}
            local b = table.remove(M.balls[s.key])
            if not b or not b.exists then
                b = spawn{ name = "Shot", shape = "sphere", material = "glowing", size = vec(w * (if long > w then 0.45 else 1), w * (if long > w then 0.45 else 1), long), position = s.at, tint = s.color or "#ffd27a", glow = 0.45, solid = false }
            end
            s.ball, s.from, s.floor = b, s.at, s.at.y
            b:move_to(s.at)
            if s.way then b.rotation = along_way(s.way) end
            if s.trail then s.tail = effect("magic-missile-trail", b, { color = s.color, size = 0.8, sound = false }) end
            if not s.to and not s.low then
                -- Walls stand still, so how far it can fly is known from the start. Those who fight don't count as walls.
                local from, far = s.at, 0
                for _ = 1, 5 do
                    local hit = raycast(from, s.way, s.left - far)
                    if not hit then break end
                    far += hit.distance
                    if hit.object and (hit.object == player or all[hit.object.id]) then
                        far += 0.8
                        from = s.at + s.way * far
                    else
                        s.left = math.min(s.left, far)
                        s.wall = true
                        break
                    end
                end
            end
        end
        local step = s.speed * dt
        local struck, over = nil, false
        if s.to then
            local u = all[s.to]
            if not u or (u.health or 1) <= 0 then
                over = true
            else
                local to = place(u) + vec(0, (u.tall or 1.7) * (u.aim or 0.6), 0) - s.at
                local gap = vector.magnitude(to)
                if gap <= step + 0.25 then
                    struck = s.to
                else
                    s.at += to / gap * step
                    s.ball.rotation = along_way(to / gap)
                end
            end
        else
            s.left -= step
            local middle, best = s.at + s.way * step * 0.5, math.huge
            for id, u in all do
                if u.team ~= s.team and not u.hidden and (u.health or 1) > 0 then
                    local at = place(u)
                    local tall, w = u.tall or 1.7, (u.wide or 0.5) + (s.width or 0.15)
                    local dx, dz = middle.x - at.x, middle.z - at.z
                    if dx * dx + dz * dz < (w + step * 0.5) ^ 2 and middle.y > at.y - 0.2 and middle.y < at.y + tall + 0.25 then
                        local gap = dx * dx + dz * dz
                        if gap < best then best, struck = gap, id end
                    end
                end
            end
            s.at += s.way * step
            -- Seen from above, everything flies over walls and at the height of a chest.
            if s.low and ground then s.at = vec(s.at.x, (ground(s.at.x, s.at.z) or s.at.y - 1) + 1, s.at.z) end
            if s.drop then s.way = unit(s.way - vec(0, s.drop * dt, 0)) end
            over = s.left <= 0
        end
        if struck or over then
            if struck or not s.to then land(s, struck) end
            spare(s)
            shots[i] = shots[#shots]
            shots[#shots] = nil
        else
            s.ball.position = s.at
        end
    end
end

-- BARS over the heads of towers, champions and creatures that are hurt, and of the troop that the player fights.
local bars = {}
local function bar(i)
    if bars[i] and bars[i].back.exists then return bars[i] end
    local at = camera.position - vec(0, 3, 0)
    bars[i] = {
        back = spawn{ name = "Bar", shape = "box", material = "plain", size = vec(1, 1, 1), position = at, tint = "#0c0e12", solid = false, shadow = false, visible = false },
        front = spawn{ name = "Bar", shape = "box", material = "glowing", size = vec(1, 1, 1), position = at, tint = "#ffffff", glow = 0.25, solid = false, shadow = false, visible = false },
        color = "", long = 0, tall = 0, on = false,
    }
    return bars[i]
end
local has_bar = {}
local function pick_bars()
    has_bar = {}
    local eye = camera.position
    local mine = player.body and all[player.body.id]
    local seen = mine and mine.seen_hit
    for id, u in all do
        if above then
            local d = place(u) - (M.look or eye)
            if (u.health or 0) > 0 and u.max and not u.hidden and not (u.unseen and u.team ~= "player") and #has_bar < 48 and d.x * d.x + d.z * d.z < 400 and (u.kind ~= "camp" and u.kind ~= "giant" or u.health < u.max) then table.insert(has_bar, id) end
        elseif (u.health or 0) > 0 and u.max and not u.hidden and not u.you and #has_bar < 10 then
            local far = vector.magnitude(place(u) - eye)
            local troop = u.kind == "troop"
            if far < (if troop then 30 else 55) and (if troop then id == seen or u.health < u.max and far < 16 else u.health < u.max or u.kind == "champion") then table.insert(has_bar, id) end
        end
    end
    for i = 1, math.max(#has_bar, #bars) do
        local u = has_bar[i] and all[has_bar[i]]
        if u then
            local b = bar(i)
            local long = if u.kind == "troop" then 0.8 elseif u.kind == "champion" then 1.3 else 3
            local tall = if u.kind == "troop" then 0.08 elseif u.kind == "champion" then 0.13 else 0.24
            if above then
                long = if u.kind == "troop" then 0.85 elseif u.kind == "champion" then 1.5 else 2.4
                tall = if u.kind == "troop" then 0.09 elseif u.kind == "champion" then 0.19 else 0.24
            end
            local color = if u.you and above then "#8be85a" elseif M.sides[u.team] then M.sides[u.team].color else "#ffd27a"
            if b.long ~= long or b.tall ~= tall then
                b.long, b.tall, b.share = long, tall, -1
                b.back.size = vec(long + tall * 0.6, tall * 1.6, 0.02)
            end
            if b.color ~= color then b.color, b.front.tint = color, color end
            local share = math.ceil(math.clamp(u.health / u.max, 0.01, 1) * 24) / 24
            if b.share ~= share then
                b.share = share
                b.front.size = vec(long * share, tall, 0.05)
            end
            if not b.on then b.on, b.back.visible, b.front.visible = true, true, true end
        elseif bars[i] and bars[i].on then
            bars[i].on, bars[i].back.visible, bars[i].front.visible = false, false, false
        end
    end
end
local function place_bars()
    if #has_bar == 0 then return end
    local d = camera.direction
    local turn = vec(0, math.deg(math.atan2(-d.x, -d.z)), 0)
    local right = unit(vec(-d.z, 0, d.x))
    if above then turn = vec(math.deg(math.asin(math.clamp(d.y, -1, 1))), turn.y, 0) end
    for i, id in has_bar do
        local u, b = all[id], bars[i]
        if u and b then
            local at = place(u) + vec(0, (u.tall or 1.8) + (if u.kind == "champion" then 0.45 else 0.35), 0)
            b.back.position, b.back.rotation = at, turn
            b.front.position, b.front.rotation = at - right * (b.long * (1 - b.share) * 0.5), turn
        end
    end
end

-- TROOPS
-- What a troop can play, by the kind of its model: nothing is asked twice.
local plays = {}
local function play(t, name, how)
    local key = `{t.type} {t.team}`
    local can = plays[key]
    if not can then
        can = {}
        for _, n in t.who.animations do can[n] = true end
        plays[key] = can
    end
    if can[name] then
        t.who:animate(name, how)
        return true
    end
    return can.Walk == true
end
local patterns = {}
local function pattern(kind, team)
    local key = `{kind} {team}`
    if patterns[key] == nil then patterns[key] = find(`Troop {key}`) or false end
    return patterns[key]
end
local number = 0
local function send_troop(kind, team, lane, back, side)
    local K = KINDS[kind]
    local key = `{kind} {team}`
    local free = M.free[key]
    local way = lanes[lane]
    local who = free and table.remove(free)
    local s = if team == "player" then -back else way.length + back
    local at = spot(lane, s, side)
    if not who or not who.exists then
        local like = pattern(kind, team)
        if like then
            who = like:copy{ name = "Troop", visible = true, position = at, solid = false }
        else
            who = spawn{ name = "Troop", shape = "capsule", size = vec(0.8, K.tall, 0.8), position = at, tint = M.sides[team].color, solid = false }
        end
    end
    local much = 1 + grows * M.time / 60
    if M.time < M.sides[team].strong_until then much *= 1 + M.sides[team].strong end
    number += 1
    local t = {
        who = who, id = who.id, kind = "troop", type = kind, team = team, name = kind, lane = lane, s = s, side = side, slot = side, at = at, tall = K.tall * (if above then 0.8 else 1) * (if much > 1.45 then 1.1 else 1), wide = K.wide,
        health = K.health * much, max = K.health * much, damage = K.damage * much, worth = math.floor(K.worth * (1 + grows * 0.5 * M.time / 60)), ready = 0, think = (number % 10) / 50, bob = number * 1.7 % 6.3, turn = 0,
    }
    table.insert(M.troops, t)
    all[t.id] = t
    -- It stands with its middle half its height above its feet.
    t.lift = who.size.y * 0.5
    t.alive = #who.animations > 0
    if t.alive then who:rest() end
    who:move_to(at + vec(0, t.lift, 0))
end

-- Whoever is beaten stays for a moment, and is used again after that.
local function away(t)
    if t.who.exists then
        t.who:move_to(t.at - vec(0, 7, 0))
        local key = `{t.type} {t.team}`
        M.free[key] = M.free[key] or {}
        table.insert(M.free[key], t.who)
    end
end
local function gone(t, i)
    all[t.id] = nil
    table.remove(M.troops, i)
    local d = t.at - camera.position
    if t.alive and t.who.exists and d.x * d.x + d.z * d.z < 2500 and play(t, "Defeat", { hold = true }) then
        M.beaten = M.beaten or {}
        table.insert(M.beaten, { who = t.who, type = t.type, team = t.team, at = t.at, till = M.time + 1.9 })
    else
        away(t)
    end
end

function hurt_troop(t, much, by, how)
    if t.health <= 0 or t.done then return end
    t.health -= much
    t.hurt = M.time
    if how and how.slow then t.slow, t.slow_until = how.slow[1], M.time + how.slow[2] end
    if how and how.stun then t.stun = M.time + how.stun end
    if by and all[by] then
        if all[by].kind == "champion" then all[by].seen_hit = t.id end
        t.angry, t.angry_until = by, M.time + 1.5
        if all[by].kind == "champion" and t.alive and t.health > 0 and not t.blow and M.time > (t.flinched or 0) + 0.45 then
            t.flinched = M.time
            play(t, "Hurt")
        end
    end
    if how and how.pull and how.from then
        local s = along(t.lane, how.from)
        t.s += math.clamp(s - t.s, -how.pull, how.pull)
    end
    if t.health <= 0 then
        local killer = by and all[by]
        burst(t.at + vec(0, 1, 0), { count = if t.alive then 5 else 9, speed = 2.4, size = 0.05, color = M.sides[t.team].color })
        if killer and killer.kind == "champion" then
            if killer.you then sound("coin", { volume = 0.5, pitch = 1 + math.random() * 0.15 }) end
            killer.last_hits = (killer.last_hits or 0) + 1
        end
        reward{ kind = "troop", team = t.team, at = t.at, by = by, worth = t.worth }
    end
end

on("hit", function(h)
    local t = all[h.object]
    if t and t.kind == "troop" then hurt_troop(t, h.damage, h.who, { slow = h.slow, stun = h.stun, pull = h.pull, from = h.from }) end
end)

-- Five times a second: whom to fight. First whoever is near, towers only when nothing else is there.
local WISH = { troop = 0, champion = 5, tower = 3, core = 3, camp = 99, giant = 99 }
local function choose(t, K)
    local best, most = nil, if above then 9 else 15
    local here = t.at
    t.push = nil
    for id, u in all do
        if above and u.lane == t.lane and u.kind == "troop" and u.team == t.team and id ~= t.id then
            -- Nobody stands inside a friend: both give way, along the lane and to the side.
            local ds, da = t.s - u.s, t.side - u.side
            local gap = math.sqrt(ds * ds + da * da)
            local room = 0.55 + (t.wide + u.wide) * 0.5
            if gap < room then
                if gap < 0.05 then ds, da, gap = 0, if t.id > u.id then 1 else -1, 1 end
                local much = (room - math.min(gap, room - 0.1)) / gap
                local p = t.push or vec(0, 0, 0)
                t.push = p + vec(ds * much, 0, da * much)
            end
        end
        if u.team ~= t.team and not u.hidden and (u.health or 1) > 0 then
            local at = place(u)
            local dx, dz = at.x - here.x, at.z - here.z
            local gap = dx * dx + dz * dz
            if gap < 400 then
                gap = math.sqrt(gap) - (u.wide or 0.5) + (WISH[u.kind] or 4) + (if id == t.target then -2 else 0)
                if above and u.kind == "champion" then
                    -- From above they leave champions alone, until one attacks a champion of theirs or stands right in front of them with nobody else there.
                    gap += if (u.attacks_until or 0) > time() then -1 else 3
                elseif id == t.angry and M.time < t.angry_until then
                    gap -= 4
                end
                if gap < most and math.abs(at.y - here.y) < 9 then
                    -- On roofs and around corners they can't get hold of anybody.
                    local clear = u.kind ~= "champion" or above and not u.unseen
                    if not clear then
                        local eye, to = here + vec(0, 1.3, 0), at + vec(0, 1.2, 0)
                        local hit = raycast(eye, unit(to - eye), vector.magnitude(to - eye) - 0.6)
                        clear = not hit or hit.object ~= nil and (hit.object == player or hit.object.id == id)
                    end
                    if clear then best, most = id, gap end
                end
            end
        end
    end
    t.target = best
end

local function mend(t, K)
    local low, who = 0.95, nil
    for _, o in M.troops do
        if o.team == t.team and o.health > 0 and o.health / o.max < low and vector.magnitude(o.at - t.at) < 9 then low, who = o.health / o.max, o end
    end
    if who then
        who.health = math.min(who.max, who.health + K.heals * (1 + grows * M.time / 60))
        burst(who.at + vec(0, 1.2, 0), { count = 4, speed = 1.2, size = 0.05, color = "#9dff9a" })
        return true
    end
end

local function march(dt, count)
    local b = M.beaten
    while b and b[1] and b[1].till < M.time do away(table.remove(b, 1)) end
    local now, eye = M.time, camera.position
    for i = #M.troops, 1, -1 do
        local t = M.troops[i]
        if t.health <= 0 or t.done then
            gone(t, i)
            continue
        end
        local K = KINDS[t.type]
        if t.blow and now >= t.blow_at then
            local id, foe = t.blow, all[t.blow]
            t.blow = nil
            if foe and (foe.health or 1) > 0 and (t.stun or 0) <= now then
                local to = unit(place(foe) - t.at)
                if foe.kind == "troop" then
                    hurt_troop(foe, t.damage, t.id)
                else
                    send("hit", { object = id, damage = t.damage * (if foe.kind == "champion" then 0.6 else 1), from = t.at, by = t.team, who = t.id })
                end
                local d = t.at - eye
                if d.x * d.x + d.z * d.z < 900 then burst(t.at + to * (t.wide + 0.7) + vec(0, t.tall * 0.6, 0), { count = 5, speed = 2.6, size = 0.04, color = "#ffe2b0" }) end
            end
        end
        t.think -= dt
        if t.think <= 0 then
            t.think = 0.2
            choose(t, K)
        end
        local dir = if t.team == "player" then 1 else -1
        local pace = K.speed * (if (t.slow_until or 0) > now then 1 - t.slow else 1)
        local still = (t.stun or 0) > now
        local foe = t.target and all[t.target]
        local moving, look = false, nil
        if still then
            moving = false
        elseif foe then
            local at = place(foe)
            local to = vec(at.x - t.at.x, 0, at.z - t.at.z)
            local gap = vector.magnitude(to) - (foe.wide or 0.5) - t.wide
            look = to
            if gap > K.reach then
                moving = true
                if not K.shoots then
                    -- Straight at it, as far as the street is wide.
                    local s, side = along(t.lane, at)
                    t.side += math.clamp(math.clamp(side, -wide - 1, wide + 1) + t.slot * 0.35 - t.side, -pace * dt, pace * dt)
                    if math.abs(s - t.s) > 0.6 then dir = if s > t.s then 1 else -1 end
                end
            elseif now >= t.ready then
                t.ready = now + K.rest * (0.9 + math.random() * 0.2)
                if K.heals and mend(t, K) then
                    play(t, "Mend")
                elseif K.shoots then
                    play(t, "Shoot")
                    t.lunge = now + 0.25
                    table.insert(M.shots, { at = t.at + vec(0, t.tall * 0.68, 0) + unit(to) * 0.55, speed = 24, to = t.target, team = t.team, who = t.id, damage = t.damage * (if foe.kind == "tower" or foe.kind == "core" then 0.8 elseif foe.kind == "champion" then 0.6 else 1), size = 0.1, color = M.sides[t.team].color })
                else
                    -- The blow lands when the fist is there.
                    play(t, "Strike")
                    t.blow, t.blow_at, t.lunge = t.target, now + 0.32, now + 0.25
                end
            end
        else
            moving = true
            t.side += math.clamp(t.slot - t.side, -pace * dt * 0.5, pace * dt * 0.5)
        end
        if moving then t.s += dir * pace * dt end
        if t.push then
            local most = pace * 0.6 * dt
            t.s += math.clamp(t.push.x * 4 * dt, -most, most)
            t.side = math.clamp(t.side + math.clamp(t.push.z * 4 * dt, -most, most), -wide - 1, wide + 1)
        end
        -- At the other end there is nothing left to do but to wait for somebody to fight.
        t.s = math.clamp(t.s, -14, lanes[t.lane].length + 14)
        local at, part = spot(t.lane, t.s, t.side)
        if above and ground then at = vec(at.x, ground(at.x, at.z) or at.y, at.z) end
        t.at = at
        -- Far away a few steps less a second can't be seen.
        local dx, dz = at.x - eye.x, at.z - eye.z
        if dx * dx + dz * dz < 3600 or (count + t.id) % 4 == 0 then
            if not look or moving and K.shoots then look = part.ahead * dir end
            local want = math.atan2(look.x, look.z)
            local turn = (want - t.turn + 3.14159) % 6.28318 - 3.14159
            t.turn += turn * math.min(dt * 9, 1)
            if t.alive then
                t.who.position = at + vec(0, t.lift, 0)
                t.who.rotation = vec(0, math.deg(t.turn), 0)
                continue
            end
            local lean = if moving then 7 elseif (t.lunge or 0) > now then 16 else 0
            t.lean = (t.lean or 0) + (lean - (t.lean or 0)) * math.min(dt * 10, 1)
            t.who.position = at + vec(0, t.lift + math.sin(now * 3.4 + t.bob) * 0.06, 0)
            t.who.rotation = vec(t.lean, math.deg(t.turn), math.sin(now * 2.1 + t.bob) * 2.5)
        end
    end
end

local function wave()
    M.wave += 1
    local size = (set.size or 1) * (1 + math.min(M.time / 60 * 0.05, 0.6))
    local sends = set.sends or TEAMS
    for lane in lanes do
        for _, team in sends do
            local row = {}
            for _ = 1, math.max(1, math.floor(1 * size + 0.3)) do table.insert(row, "bruiser") end
            for _ = 1, math.max(1, math.floor(3 * size + 0.3)) do table.insert(row, "runner") end
            if M.wave % 2 == 0 then table.insert(row, "mender") end
            for i, kind in row do
                local line = (i - 1) // 3
                local side = ((i - 1) % 3 - 1) * wide * 0.62 + (if line % 2 == 1 then wide * 0.25 else 0)
                send_troop(kind, team, lane, line * 2.1, side)
            end
        end
    end
    send("wave", M.wave)
end

-- THE DISPLAY: only what has changed is painted again.
local shown = {}
local function show(name, v)
    if shown[name] ~= v then
        shown[name] = v
        menu.set(name, v)
    end
end
local corners = nil
local function measure()
    if set.corners then
        local c = set.corners
        corners = { vec(c[1], 0, c[2]), c[3] }
        M.corners = c
        return
    end
    local low, high = vec(1e9, 0, 1e9), vec(-1e9, 0, -1e9)
    for i in lanes do
        for s = 0, lanes[i].length, 8 do
            local p = spot(i, s, 0)
            low, high = vec(math.min(low.x, p.x), 0, math.min(low.z, p.z)), vec(math.max(high.x, p.x), 0, math.max(high.z, p.z))
        end
    end
    local middle, size = (low + high) * 0.5, math.max(high.x - low.x, high.z - low.z) * 0.5 + 12
    corners = { middle - vec(size, 0, size), size * 2 }
end
-- The own base is always at the bottom of the map, whichever way the lanes run.
local flip = 1
local function on_map(p)
    local q = (p - corners[1]) / corners[2]
    local x, y = q.x, q.z
    if flip == -1 then x, y = 1 - x, 1 - y end
    return math.floor(x * 300 + 0.5) / 300, math.floor(y * 300 + 0.5) / 300
end
-- What never changes on the map: the lanes, and the river and ways where there is no land to be seen under them.
local drawn
local function lines(marks, points, size, color)
    for i = 1, #points - 1 do
        local a, b = points[i], points[i + 1]
        local x, y = on_map(vec(a[1], 0, a[2]))
        local to_x, to_y = on_map(vec(b[1], 0, b[2]))
        table.insert(marks, { x = x, y = y, to_x = to_x, to_y = to_y, size = size, color = color })
    end
end
local function ground_plan()
    drawn = {}
    if above and land then return end
    if above then
        for _, w in set.ways or {} do lines(drawn, w, 11, "#6d7f58") end
        if set.river then lines(drawn, set.river, 24, "#2f7d8c") end
        for _, l in set.lanes or {} do
            local flat = {}
            for i, p in l.points do flat[i] = { p[1], p[3] } end
            lines(drawn, flat, 17, "#a8946a")
        end
        return
    end
    for i, l in lanes do
        for s = 4, l.length - 4, l.length / 26 do
            local x, y = on_map(spot(i, s, 0))
            table.insert(drawn, { x = x, y = y, size = 3, color = l.color })
        end
    end
end
-- Only who is on the map is decided here. The engine keeps every mark with an `object` where that is, in every picture of the display.
local function draw_map()
    if not corners or set.map == false then return end
    if not drawn then
        ground_plan()
        menu.set("marks_area", { corners[1].x, corners[1].z, corners[2], flip })
    end
    local marks = table.clone(drawn)
    local heads = {}
    for id, u in all do
        if (u.health or 1) > 0 and not u.hidden and (M.sides[u.team] or above and not u.unseen) and not (u.unseen and u.team ~= "player") then
            if not M.sides[u.team] then
                table.insert(marks, { object = id, size = if u.kind == "giant" then 18 else 8, color = "#f2c84f", icon = if u.kind == "giant" then "crown" else nil })
                continue
            end
            local color = M.sides[u.team].color
            if u.kind == "troop" then
                table.insert(marks, { object = id, size = 6, color = color })
            elseif u.kind == "tower" then
                table.insert(marks, { object = id, size = 20, color = color, icon = "shield" })
            elseif u.kind == "core" then
                table.insert(marks, { object = id, size = 30, color = color, icon = "gem" })
            elseif u.kind == "champion" and (not u.you or above) then
                table.insert(heads, { object = id, size = if u.you then 27 else 23, color = color, line = if u.you then "#ffffff" else nil, text = if above then string.sub(u.name, 1, 1) else nil })
            end
        end
    end
    for _, m in M.marks or {} do
        if m.on then
            local x, y = on_map(m.at)
            table.insert(marks, { x = x, y = y, size = 18, color = m.color, icon = m.icon })
        end
    end
    -- Champions lie over everything else.
    for _, h in heads do table.insert(marks, h) end
    table.insert(marks, if above then { view = true, size = 2, color = "#ffffff" } else { player = true, size = 20, color = "#ffffff" })
    menu.set("marks", marks)
end

-- WHO SEES WHOM: champions, and troops on the map, are only seen where somebody of the other side is near.
local sight = set.sight or 0
local function bush_of(p)
    for i, b in M.bushes do
        local dx, dz = p.x - b[1], p.z - b[2]
        if dx * dx + dz * dz < b[3] * b[3] then return i end
    end
end
local function look_around()
    local eyes = { player = {}, enemy = {} }
    for _, u in all do
        if eyes[u.team] and not u.hidden and (u.health or 1) > 0 then table.insert(eyes[u.team], place(u)) end
    end
    for _, u in all do
        if (u.kind == "champion" or u.kind == "troop") and not u.hidden then
            local at, seen = place(u), false
            local bush = u.kind == "champion" and (u.fights_until or 0) < time() and bush_of(at)
            for _, p in eyes[if u.team == "player" then "enemy" else "player"] do
                local dx, dz = p.x - at.x, p.z - at.z
                local gap = dx * dx + dz * dz
                if gap < sight * sight and (not bush or gap < 6 or bush_of(p) == bush) then seen = true break end
            end
            u.unseen = not seen or nil
            if u.kind == "champion" and u.team == "enemy" and not M.over and u.who.visible ~= seen then u.who.visible = seen end
        end
    end
end

local function display()
    show("clock", clock(M.time))
    for _, team in TEAMS do
        show(`{team}_kills`, M.sides[team].kills)
        show(`{team}_towers`, M.sides[team].towers)
    end
    show("next_wave", if M.time < (set.first or 8) then `First wave in {math.ceil(M.next)}` else "")
    local old = #M.feed > 0 and M.feed[#M.feed].till < M.time
    if old then table.remove(M.feed) end
    if old or M.feed_new then
        M.feed_new = nil
        local rows = {}
        for _, f in M.feed do table.insert(rows, { words = f.words, color = f.color }) end
        menu.set("feed", rows)
    end
end

function start()
    if #lanes > 0 then
        measure()
        local _, first = spot(1, 0, 0)
        if first.ahead.z > 0.1 and not above then flip = -1 end
    end
    if set.display ~= false then
        menu.show("hud-lanes", { player_name = M.sides.player.name, enemy_name = M.sides.enemy.name, player_color = M.sides.player.color, enemy_color = M.sides.enemy.color, player_kills = 0, enemy_kills = 0, player_towers = 0, enemy_towers = 0, clock = "0:00", feed = {}, next_wave = "" })
        if set.map ~= false and #lanes > 0 then menu.show("hud-map", { marks = {} }) end
        every(0.25, display)
        every(0.34, draw_map)
        every(0.15, pick_bars)
    end
    if sight > 0 then every(0.2, look_around) end
    -- Money that comes by itself.
    every(1, function()
        if M.over or M.time < 1 then return end
        for id, u in all do
            if u.kind == "champion" then earn(id, income) end
        end
    end)
end

on("cutscene_start", function() quiet = true end)
on("cutscene_end", function() quiet = false end)

local count = 0
function update(dt)
    if quiet then return end
    count += 1
    if not M.over then
        M.time += dt
        if limit and M.time > limit * 60 then
            local a, b = M.sides.player, M.sides.enemy
            local mine, theirs = a.towers * 10 + a.kills, b.towers * 10 + b.kills
            finish(if mine >= theirs then "player" else "enemy", "time")
        end
        M.next -= dt
        if M.next <= 0 and #lanes > 0 then
            M.next += every_wave
            wave()
        end
    end
    fly(dt)
    march(dt, count)
    place_bars()
end

function loaded(s)
    field = player.data.field
    all, M = field.all, player.data.lanes
    M.ways = lanes
    -- Troops stand in two lists, which are one again here.
    for id, u in all do
        if u.kind == "troop" then all[id] = nil end
    end
    for _, t in M.troops do
        t.id = t.who.id
        all[t.id] = t
    end
    shown, drawn = {}, nil
    M.feed_new = true
end
