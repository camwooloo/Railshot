-- The champions of the computer in a match that is seen from above: where they go, whom they fight, when they go home. One object without a shape plays all of them.
-- Each gives orders like those of a player: send("order", ..) and send("learn", ..) are explained in champion. A script of this name in the project replaces it, for a mind of your own.
-- What a champion has in its data counts here: skill (0 easy to 1 hard), lane, and role: "lane", or "jungle" for somebody who lives on the creatures between the lanes.
-- Settings in data: group (minutes until they go together, 9), everybody (true: the computer plays the person's champion too, for trying things out).
local set = self.data
local S = {}                            -- what each of them has in mind
local together = {}                     -- the lane that a side goes for late in a match
local defend = {}                       -- the lane where the other side comes in numbers
local prize = {}                        -- the great creature that a side goes for
local group = (set.group or 9) * 60

local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, 1)
end
local function far(a, b) return math.sqrt((a.x - b.x) ^ 2 + (a.z - b.z) ^ 2) end
local function place(o) return o.at or o.who.feet end
local function spot(l, s, off)
    local parts = l.parts
    local p = parts[#parts]
    for _, q in parts do
        if s < q.from + q.long then p = q break end
    end
    return p.a + p.ahead * (s - p.from) + p.side * off
end
local function along(l, at)
    local most, s = math.huge, 0
    for _, p in l.parts do
        local to = at - p.a
        local t = math.clamp(vector.dot(to, p.ahead), 0, p.long)
        local off = vector.magnitude(to - p.ahead * t)
        if off < most then most, s = off, p.from + t end
    end
    return s, most
end

-- The same order again is only said now and then.
local function order(id, s, o)
    local old = s.order
    if old and old.kind == o.kind and old.target == o.target and time() - s.told < 1.5 and (not o.to or far(old.to, o.to) < 0.5) then return end
    s.order, s.told = o, time()
    player.data.field.all[id].wants = o
    o.object = id
    send("order", o)
end
local function cast(id, n, to)
    send("order", { object = id, kind = "cast", n = n, to = to })
end

-- What is around somebody.
local function around(u, all)
    local a = { foes = 0, friends = 1, troops = {}, company = 0 }
    local weak = 9
    for id, o in all do
        if o.hidden or (o.health or 1) <= 0 then continue end
        local gap = far(place(o), u.at)
        if o.kind == "champion" then
            if o.team == u.team then
                if o ~= u and gap < 13 then a.friends += 1 end
            elseif not o.unseen and gap < 13 then
                a.foes += 1
                local score = o.health / o.max + gap * 0.06
                if gap < 11.5 and score < weak then weak, a.foe, a.foe_id, a.gap = score, o, id, gap end
            end
        elseif o.kind == "troop" and o.team ~= u.team then
            if gap < u.reach + 4 then table.insert(a.troops, { id = id, o = o, gap = gap }) end
        elseif (o.kind == "tower" or o.kind == "core") and o.team ~= u.team and gap < 16 then
            a.tower, a.tower_id, a.tower_gap = o, id, gap
        end
    end
    if a.tower then
        for _, t in player.data.lanes.troops do
            if t.team == u.team and not t.done and far(t.at, a.tower.at) < 9 then a.company += 1 end
        end
    end
    return a
end

-- Abilities against a champion: the better the player, the more they think ahead.
local function use(id, u, s, a, flee)
    local o, skill = a.foe, u.skill
    local part = u.health / u.max
    for i, b in u.abilities do
        if u.ranks[i] > 0 and u.ready[i] <= time() and u.mana >= b.cost and math.random() < 0.2 + skill * 0.35 then
            local kind = b.does
            if kind == "shield" or kind == "heal" then
                if part < 0.7 and time() - (u.hurt or -9) < 1.5 then return cast(id, i, u.at) end
            elseif kind == "dash" then
                if flee then
                    if part < 0.3 then return cast(id, i, u.at + unit(u.home - u.at) * b.range) end
                elseif o and part > 0.45 and a.friends >= a.foes and a.gap > 2 and a.gap < b.range + u.reach and not (a.tower and a.tower_gap < 11) then
                    return cast(id, i, place(o))
                end
            elseif o and a.gap < b.range * 0.92 and (u.mana > u.max_mana * 0.3 or o.health < o.max * 0.45) and (i < 4 or o.health < o.max * 0.75 or a.foes > 1) then
                local old = S[a.foe_id .. "seen"]
                local to = place(o)
                local wait = if kind == "blast" or kind == "zone" then b.wait or 0.5 else a.gap / ((b.speed or 36) * 0.55)
                if old and time() > old.time then to += (to - old.at) / (time() - old.time) * (wait * skill) end
                local off = (1 - skill) * 1.7
                return cast(id, i, to + vec((math.random() - 0.5) * 2 * off, 0, (math.random() - 0.5) * 2 * off))
            end
        end
    end
end

local function camp_for(u, all)
    local best, most = nil, 1e9
    local side = if u.team == "player" then 1 else -1
    for id, o in all do
        if o.kind == "camp" and (o.health or 0) > 0 and (o.at.z - o.at.x) * side > 0 then
            local gap = far(o.at, u.at)
            if gap < most then best, most = id, gap end
        end
    end
    return best
end

-- How many of the own side are after somebody already.
local function hunters(id, u, foe)
    local n = 0
    for other, s in S do
        if other ~= id and s.mode and s.order and s.order.target == foe and time() - s.told < 1.6 then
            local o = player.data.field.all[other]
            if o and o.team == u.team then n += 1 end
        end
    end
    return n
end

local function think(id, u, s, all, M)
    if u.points > 0 then
        for _, n in { 4, s.first, 1, 2, 3 } do send("learn", { object = id, n = n }) end
    end
    if u.hidden then
        s.mode, s.order = "lane", nil
        return
    end
    local part, skill = u.health / u.max, u.skill
    local a = around(u, all)
    local dir = if u.team == "player" then 1 else -1

    -- HOME when it gets dangerous, and back when all is well again.
    if s.mode ~= "home" and (part < 0.28 - skill * 0.1 or a.foes > a.friends and part < 0.42) then s.mode = "home" end
    if s.mode == "home" then
        if part > 0.93 and u.mana > u.max_mana * 0.75 then
            s.mode = "lane"
        else
            local calm = time() - (u.hurt or -9) > 2.5 and a.foes == 0 and not (a.tower and a.tower_gap < 12)
            if s.order and s.order.kind == "recall" and time() - (u.hurt or -9) > 1 and time() - s.told < 5 then return end
            use(id, u, s, a, true)
            if calm and far(u.at, u.home) > 30 then
                s.order, s.told = { kind = "recall" }, time()
                return send("order", { object = id, kind = "recall" })
            end
            return order(id, s, { kind = "move", to = u.home })
        end
    end

    local lane = defend[u.team] or (if M.time > group and together[u.team] then together[u.team] else s.lane)
    local l = M.ways[lane] or M.ways[1]
    local here, off = along(l, u.at)

    -- TOWERS are no place to be alone.
    if a.tower and a.tower_gap < 9.6 and a.company < 2 and a.tower.health > 0 then
        return order(id, s, { kind = "move", to = spot(l, math.clamp(here - dir * 9, 2, l.length - 2), 0) })
    end

    -- A FIGHT, if it can be won.
    if a.foe then
        local theirs = a.foe.health / a.foe.max
        local sheltered = a.tower and far(place(a.foe), a.tower.at) < 9.5 and a.company < 3
        local brave = part * a.friends * (1 + u.level * 0.06) > theirs * a.foes * (1 + (a.foe.level or 1) * 0.06) * (0.92 - skill * 0.2)
        -- They trade a few blows and go back to their troops for a while, unless it is about to be decided, a whole group fights, or they are struck themselves.
        local now, bold = time(), M.boldness or 0.35
        local struck = now - (u.struck_at or -9) < 1.5 and now > (s.rest or 0)
        local decided = theirs < 0.18 + 0.2 * skill
        local group_fight = M.time > group and a.friends >= 2 and a.foes >= 2
        local crowd = hunters(id, u, a.foe_id) >= (if group_fight then 2 else 1)
        local willing = decided or group_fight or struck or now > (s.calm or 0)
        if willing and not (crowd and not decided and not struck) then
            use(id, u, s, a, false)
            if (brave and part > 0.35 or theirs < 0.2) and not sheltered and (a.gap < u.reach + (if decided or group_fight then 3.5 else 1)) then
                s.chase = s.chase or now
                if now - s.chase < (if decided or group_fight then 5 else 1.5 + 2 * bold) then return order(id, s, { kind = "attack", target = a.foe_id }) end
            end
        end
        if s.chase and now - s.chase > 1.5 + 2 * bold then
            s.chase, s.rest = nil, now + 4 - 3 * bold
            s.calm = now + (16 - 13 * bold) * (0.7 + math.random() * 0.6) * (if u.level < 3 then 1.4 else 1)
        end
    else
        s.chase = nil
    end

    -- THE GREAT ONE, when the side goes for it.
    local great = prize[u.team] and all[prize[u.team]]
    if great and (great.health or 0) > 0 and part > 0.5 and (u.role == "jungle" or s.lane ~= 1) then
        if far(u.at, great.at) > 9 then return order(id, s, { kind = "move", to = great.at }) end
        use(id, u, s, { foe = great, foe_id = prize[u.team], gap = far(u.at, great.at), friends = 3, foes = 1 }, false)
        return order(id, s, { kind = "attack", target = prize[u.team] })
    end

    -- CREATURES, for whoever lives on them, with a visit to a lane now and then.
    if u.role == "jungle" and M.time < group and time() > (s.visits or 0) then
        local c = part > 0.42 and camp_for(u, all)
        if c then
            local o = all[c]
            if far(u.at, o.at) < u.reach + 3 then
                use(id, u, s, { foe = o, foe_id = c, gap = far(u.at, o.at), friends = 1, foes = 1 }, false)
                return order(id, s, { kind = "attack", target = c })
            end
            if u.level >= 5 and time() > (s.visited or 0) + 75 and part > 0.75 then
                s.visits, s.visited, s.lane = time() + 26, time(), math.random(1, #M.ways)
            end
            return order(id, s, { kind = "move", to = o.at })
        end
    end

    -- THE LANE: behind the own troops, for the last blow.
    local hits = u.strikes or 24
    local last, low = nil, nil
    for _, t in a.troops do
        if t.o.health <= hits * (1.05 + (1 - skill) * 0.5) and t.gap < u.reach + 2.5 and (not last or t.gap < last.gap) then last = t end
        if not low or t.o.health < low.o.health then low = t end
    end
    if last and not (a.foe and a.gap < 5 and part < 0.5) then return order(id, s, { kind = "attack", target = last.id }) end
    local front, mine, theirs = nil, 0, 0
    for _, t in M.troops do
        if t.lane == lane and not t.done then
            if t.team == u.team then
                if math.abs(t.s - here) < 14 then mine += 1 end
                if not front or t.s * dir > front then front = t.s * dir end
            elseif math.abs(t.s - here) < 14 then
                theirs += 1
            end
        end
    end
    if a.tower and a.company >= 2 and (a.tower_gap < 14) and #a.troops < 2 and not (a.foe and a.gap < 6) then
        return order(id, s, { kind = "attack", target = a.tower_id })
    end
    if low and off < 9 and (s.push or M.time > group or mine > theirs + 1) then
        -- Into the middle of a crowd.
        if #a.troops >= 3 and u.mana > u.max_mana * 0.55 then
            for i, b in u.abilities do
                if i < 4 and b.radius and u.ranks[i] > 0 and u.ready[i] <= time() and (b.does == "bolt" or b.does == "blast" or b.does == "zone") and math.random() < 0.12 then return cast(id, i, place(low.o)) end
            end
        end
        return order(id, s, { kind = "attack", target = low.id })
    end
    if time() > (s.side_until or 0) then
        s.side, s.side_until = (math.random() - 0.5) * 4.4, time() + 1.2 + math.random() * 1.8
        s.push = math.random() < 0.3 + 0.2 * skill
    end
    local want = if front then front * dir - dir * (u.reach * 0.45 + 1.5) else (if dir == 1 then l.length * 0.27 else l.length * 0.73)
    -- No further than where the next tower can reach, unless troops are there.
    for _, o in all do
        if (o.kind == "tower" or o.kind == "core") and o.team ~= u.team and (o.health or 0) > 0 then
            local at, side = along(l, o.at)
            if side < 9 and not (a.tower == o and a.company >= 2) then
                want = if dir == 1 then math.min(want, at - 11) else math.max(want, at + 11)
            end
        end
    end
    -- In steps along the lane, so that the way there is always short.
    local next = if off > 14 then here else here + math.clamp(want - here, -16, 16)
    local to = spot(l, math.clamp(next, 2, l.length - 2), s.side)
    if far(to, u.at) > 1.2 then order(id, s, { kind = "move", to = to }) end
end

-- What a whole side does together.
local function plan()
    local M, field = player.data.lanes, player.data.field
    if not M or not M.ways then return end
    local up, levels = { player = 0, enemy = 0 }, { player = 0, enemy = 0 }
    for _, u in field.all do
        if u.kind == "champion" and not u.hidden then
            up[u.team] += 1
            levels[u.team] += u.level
        end
    end
    for _, team in { "player", "enemy" } do
        local other = if team == "player" then "enemy" else "player"
        prize[team] = nil
        if up[team] >= 3 and up[team] > up[other] and levels[team] / up[team] >= 7 then
            local from = field.all
            for id, o in from do
                if o.kind == "giant" and (o.health or 0) > 0 then prize[team] = id end
            end
        end
        -- Whoever comes close to a tower of theirs in numbers is met there.
        local count, threat, worst = {}, nil, 0
        for _, u in field.all do
            if u.kind == "champion" and u.team == other and not u.hidden and not u.unseen then
                for i, l in M.ways do
                    local s, off = along(l, u.at)
                    if off < 9 and (if team == "player" then s < l.length * 0.44 else s > l.length * 0.56) then
                        count[i] = (count[i] or 0) + 1
                        if count[i] > worst then threat, worst = i, count[i] end
                        break
                    end
                end
            end
        end
        defend[team] = if worst >= 2 and (M.time > group or worst >= 3) then threat else nil
        if M.time > group and time() > (together[team .. "until"] or 0) then
            together[team .. "until"] = time() + 40
            -- Where the other side has the least left.
            local best, most = 1, 1e9
            for i in M.ways do
                local left = math.random() * 900
                for _, o in field.all do
                    if o.kind == "tower" and o.team == other and o.lane == i then left += o.health end
                end
                if left < most then best, most = i, left end
            end
            together[team] = best
        end
    end
end

local turn = 0
function start()
    every(3, plan)
    -- A few of them at a time.
    every(0.05, function()
        local M, field = player.data.lanes, player.data.field
        if not M or not M.ways or #M.ways == 0 or M.over then return end
        turn = (turn + 1) % 4
        for id, u in field.all do
            if u.kind == "champion" and u.reach and id % 4 == turn and (not u.you or set.everybody) then
                local s = S[id]
                if not s then
                    s = { mode = "lane", lane = math.min(u.lane, #M.ways), first = math.random(1, 3), told = 0, side = 0 }
                    S[id] = s
                end
                think(id, u, s, field.all, M)
            end
        end
    end)
    every(0.4, function()
        for id, u in player.data.field.all do
            if u.kind == "champion" then S[id .. "seen"] = { at = place(u), time = time() } end
        end
    end)
end

function loaded() S = {} end
