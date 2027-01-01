-- Somebody who fights: guards a place, sees and hears, finds the way around walls, calls others, surrounds, takes cover, searches and goes home again.
-- Put it on a character that can move, such as character/NAME or anime-heroine, with "rules" for the scene's hearts and "hero" so that the player can hit back.
-- Settings in data, all optional. kind: fighter, brute (slow and strong), scout (quick, dodges) or caster (throws light from far away and hides).
-- skill: 0 easy to 1 hard (0.5). health, damage, speed (when running, m/s), sees (18 m), angle (140 degrees), hears (9 m).
-- patrol: a list of places [[x,y,z], ...] to walk along, or roams: metres to wander (0 stands still). leash: how far it follows from home (45 m).
-- color of its light. team: enemy, or player for a friend who follows and fights along; other names fight everyone else.
local set = self.data
local KINDS = {
    fighter = { health = 60, damage = 15, speed = 4.4, reach = 1.7, move = "Strike", hit = 0.29, rest = 1.3 },
    brute = { health = 160, damage = 35, speed = 3.3, reach = 2.2, move = "Smash", hit = 0.72, rest = 2.1 },
    scout = { health = 40, damage = 10, speed = 5.8, reach = 1.6, move = "Strike", hit = 0.29, rest = 0.9 },
    caster = { health = 40, damage = 15, speed = 4.0, reach = 15, move = "Cast", hit = 0.84, rest = 2.0 },
}
local kind = if KINDS[set.kind] then set.kind else "fighter"
local K = KINDS[kind]
local skill = math.clamp(set.skill or 0.5, 0, 1)
local health, damage = set.health or K.health, set.damage or K.damage
local full = health
local run = set.speed or K.speed
local sees, angle, hears = set.sees or 18, set.angle or 140, set.hears or 9
local leash, roams = set.leash or 45, set.roams or 0
local team = set.team or "enemy"
local color = set.color or (if team == "player" then "#7ad0ff" elseif kind == "caster" then "#c07aff" else "#ff6a3a")
local tall = self.tall
local reach = K.reach * (if kind == "caster" then 1 else math.max(tall / 1.75, 0.6))

-- What everybody on the field knows.
local field = player.data.field
if not field then
    field = { all = {}, turns = {}, left = 0 }
    player.data.field = field
end

local home, facing = self.feet, self.position
local state = "guard"                  -- guard, look, fight, search, home or beaten
local target, last, last_way = nil, nil, vec(0, 0, 0)
local notice, seen_at = 0, -100        -- how sure it is, from 0 to 1, and when it last saw its target
local busy, ready_at, hurt_until = 0, 0, 0
local stop, step_at, spots = 1, 0, {}
local hide, hide_until, hidden = nil, 0, false
local ran, round = false, nil
local mark, mark_until, pips, pips_until = nil, 0, nil, 0
local ball, lamp, ball_at, ball_way, ball_left = nil, nil, nil, nil, 0
local still = false                    -- while a cutscene plays
local think

local function flat(v) return vec(v.x, 0, v.z) end
local function far(a, b) return vector.magnitude(flat(a - b)) end
local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, 1)
end
local function feet_of(who) return if who == player then player.position else who.feet end
local function alive(who)
    if who == player then return player.exists end
    return who.exists and field.all[who.id] ~= nil
end

-- Animations by what they are for, so that imported characters with other names work too.
local moves = {}
for _, name in self.animations do moves[string.lower(name)] = name end
local function play(names, how)
    for _, want in names do
        for low, name in moves do
            if string.find(low, want, 1, true) then return self:animate(name, how) end
        end
    end
    return 0
end
local function face(name) pcall(function() self.face = name end) end
local function pose(name) if moves[string.lower(name or "")] or not name then self.animation = name end end

-- A splinter of light over the head: yellow when it has noticed something, red when it has found someone.
local function show(tint, seconds)
    if team == "player" or set.marks == false then return end
    if not mark then
        mark = spawn{ name = "Mark", shape = "crystal", material = "glowing", size = vec(0.09, 0.26, 0.09), position = self.position, glow = 0.9, solid = false }
    end
    mark.tint, mark.visible, mark_until = tint, true, time() + seconds
    mark:move_to(self.feet + vec(0, tall + 0.35, 0))
end

local function show_health()
    if not pips then
        pips = {}
        for i = 1, 5 do
            pips[i] = spawn{ name = "Health", shape = "sphere", material = "glowing", size = vec(0.05, 0.05, 0.05), position = self.position, tint = color, glow = 0.7, solid = false }
        end
    end
    pips_until = time() + 4
    for i, p in pips do p.visible = health > (i - 1) / 5 * full end
end

-- Everybody who fights against this one, the nearest first.
local function foes()
    local list = {}
    if team ~= "player" and player.exists then table.insert(list, player) end
    for id, other in field.all do
        if other.team ~= team and other.who.exists then table.insert(list, other.who) end
    end
    local here = self.feet
    table.sort(list, function(a, b) return far(feet_of(a), here) < far(feet_of(b), here) end)
    return list
end

local function call_others()
    send("alarm", { from = self.id, team = team, at = self.feet, target = target, place = last })
end

local function find(who, tell)
    local new = state ~= "fight"
    target, last, seen_at, notice, state = who, feet_of(who), time(), 1, "fight"
    self:watch(target)
    if not new then return end
    face("angry")
    show("#ff3a2a", 1.6)
    hide, ran = nil, false
    -- A moment of surprise, longer for the easy ones.
    ready_at = math.max(ready_at, time() + 0.9 - 0.6 * skill)
    sound("warning", { at = self.position, volume = 0.5, pitch = if kind == "brute" then 0.7 else 1.1 })
    send("spotted", self.id)
    if tell then call_others() end
end

local function calm(next)
    state, target, notice = next, nil, 0
    self:watch()
    field.turns[self.id] = nil
    face(nil)
    pose(nil)
end

-- Only some attack at the same time. The others keep around and wait for their turn.
local function my_turn()
    local most, now = 1 + math.floor(skill * 2 + 0.5), 0
    for id, t in field.turns do
        if t.till < time() or not field.all[id] then
            field.turns[id] = nil
        elseif t.target == target and id ~= self.id then
            now += 1
        end
    end
    if now >= most then return false end
    field.turns[self.id] = { till = time() + 2.5, target = target }
    return true
end

local function hurt(who, much)
    if who == player then
        if (player.data.safe_until or 0) < time() then send("hurt", self.position) end
    else
        send("hit", { object = who.id, damage = much, from = self.position, by = team })
    end
end

-- A blow with the hands. It can be seen coming, and misses whoever steps away.
local function blow()
    local pace = 0.75 + 0.35 * skill
    busy = time() + play({ string.lower(K.move), "attack", "punch", "slash", "swing", "strike" }, { speed = pace })
    if busy <= time() then
        -- Without an animation the whole body jumps ahead.
        busy = time() + 0.5
    end
    self:stop_walking()
    sound("whoosh", { at = self.position, pitch = if kind == "brute" then 0.6 else 0.9, volume = 0.5 })
    ready_at = busy + K.rest * (1.5 - 0.8 * skill) * (0.7 + math.random() * 0.6)
    local at_whom = target
    after(K.hit / pace * 0.7, function()
        if state == "beaten" or time() < hurt_until then return end
        self:shove(unit(flat(feet_of(at_whom) - self.feet)) * (if kind == "brute" then 2.5 else 4))
    end)
    after(K.hit / pace, function()
        if state == "beaten" or time() < hurt_until or not alive(at_whom) then return end
        local way = feet_of(at_whom) - self.feet
        if kind == "brute" then
            burst(self.feet + unit(flat(way)) * 1.1, { count = 22, speed = 4, color = color })
            sound("punch", { at = self.position, pitch = 0.6 })
            if far(player.position, self.feet) < 9 then camera.shake(0.35) end
        end
        if vector.magnitude(flat(way)) < reach + 0.35 and math.abs(way.y) < tall then
            sound("punch", { at = self.position, pitch = 1, volume = 0.8 })
            hurt(at_whom, damage)
        end
        field.turns[self.id] = nil
    end)
end

-- A ball of light that flies straight ahead. Walls and friends stop it, and one can step aside.
local function throw()
    local pace = 0.85 + 0.35 * skill
    local long = play({ "cast", "throw", "shoot", "attack" }, { speed = pace })
    local wait = if long > 0 then K.hit / pace else 0.5
    busy = time() + math.max(long, 0.7)
    self:stop_walking()
    ready_at = busy + K.rest * (1.5 - 0.8 * skill) * (0.7 + math.random() * 0.6)
    sound("magic-charge", { at = self.position, volume = 0.35 })
    if not ball then
        ball = spawn{ name = "Bolt", shape = "sphere", material = "glowing", size = vec(0.24, 0.24, 0.24), position = self.position, tint = color, glow = 2.6, solid = false, visible = false }
        lamp = spawn{ name = "Bolt light", shape = "none", position = self.position, solid = false, light = { color = color, intensity = 0, range = 6, bounce = false } }
    end
    local at_whom, before = target, feet_of(target)
    after(wait - 0.25, function() if alive(at_whom) then before = feet_of(at_whom) end end)
    after(wait, function()
        if state == "beaten" or time() < hurt_until or not alive(at_whom) then return end
        local to = feet_of(at_whom)
        ball_at = self.feet + vec(0, tall * 0.72, 0) + unit(flat(to - self.feet)) * 0.55
        -- The good ones aim at where somebody is going to be.
        local flies = vector.magnitude(to - self.feet) / 13
        to += (to - before) * 4 * flies * skill
        ball_way = unit(to + vec(0, 1.1, 0) - ball_at) * 13
        ball_left = 2.2
        ball.visible, lamp.light = true, 10
        ball:move_to(ball_at)
        lamp:move_to(ball_at)
        sound("whoosh", { at = ball_at, pitch = 1.2, volume = 0.8 })
        field.turns[self.id] = nil
    end)
end

local function fly(dt)
    local step = ball_way * dt
    ball_left -= dt
    local hit = raycast(ball_at, ball_way, 13 * dt + 0.1)
    local struck = nil
    if hit and hit.object ~= self then struck = hit.object end
    -- A little wider than a ray for whoever it was meant for.
    if not struck and player.exists and team ~= "player" and vector.magnitude(player.position + vec(0, 1, 0) - ball_at) < 0.55 then struck = player end
    if struck or ball_left <= 0 then
        burst(ball_at, { count = 20, speed = 4, size = 0.08, color = color })
        sound("break", { at = ball_at, pitch = 1.5, volume = 0.5 })
        if struck == player then
            if team ~= "player" then hurt(player, damage) end
        elseif struck then
            hurt(struck, damage)
        end
        ball_way, ball.visible, lamp.light = nil, false, 0
        return
    end
    ball_at += step
    ball.position, lamp.position = ball_at, ball_at
end

-- The place around the target that is this one's own, so that they come from all sides.
local function around(wide)
    local ids = {}
    for id, other in field.all do
        if other.target == target and other.team == team then table.insert(ids, id) end
    end
    table.sort(ids)
    local n = table.find(ids, self.id) or 1
    local to = self.feet - feet_of(target)
    local now = math.atan2(to.x, to.z)
    local first = field.all[ids[1] or self.id]
    local base = if first and first.who ~= self and first.who.exists then first.who.feet - feet_of(target) else to
    local want = math.atan2(base.x, base.z) + (n - 1) * 6.283 / math.max(#ids, 1)
    local turn = (want - now + 3.1416) % 6.2832 - 3.1416
    -- Along the circle and never straight through the middle.
    now += math.clamp(turn, -0.8, 0.8)
    return feet_of(target) + vec(math.sin(now), 0, math.cos(now)) * wide
end

local function fight_near(gap, clear)
    if clear and gap < reach and time() > ready_at and my_turn() then return blow() end
    if gap < reach * 0.8 and time() < ready_at then
        -- A step back between two blows.
        pose(nil)
        return self:walk_to(around(reach + (if kind == "scout" then 2.4 else 0.9)), { speed = run * 0.5 })
    end
    if time() > ready_at - 0.5 and my_turn() then
        pose(nil)
        return self:walk_to(target, { speed = run, near = reach * 0.75 })
    end
    self:walk_to(around(if kind == "brute" then 3.2 else 3.8 + (self.id % 3) * 0.5), { speed = if gap > 7 then run else run * 0.55 })
    pose(if self.walking == "arrived" then "Ready" else nil)
end

local function fight_far(gap, clear)
    if hide then
        if not hidden then
            self:walk_to(hide.hide, { speed = run })
            if self.walking == "stuck" then hide = nil end
            if hide and far(self.feet, hide.hide) < 0.5 then hidden, hide_until = true, time() + 0.5 + (1.4 - skill) * math.random() end
            return
        end
        if gap < 4 then hide = nil return end
        if time() < hide_until or time() < ready_at then return end
        self:walk_to(hide.peek, { speed = run * 0.7 })
        if clear and my_turn() then
            throw()
            hidden = false
        elseif time() > hide_until + 3 then
            -- There is nobody to see from here any more.
            hide = nil
        end
        return
    end
    if clear and time() > ready_at and gap < reach and my_turn() then
        throw()
        if set.cover ~= false then
            hide, hidden = self:find_cover(target, { far = 11 }), false
        end
        return
    end
    if gap < 5 then
        hide, hidden = if set.cover ~= false then self:find_cover(target, { far = 14 }) else nil, false
        if not hide then self:walk_to(around(8), { speed = run }) end
    elseif gap > reach * 0.8 or not clear then
        self:walk_to(target, { speed = run, near = reach * 0.6 })
        if clear and gap < reach * 0.7 then self:stop_walking() end
    elseif not self.walking or self.walking == "arrived" then
        self:walk_to(around(gap), { speed = run * 0.4 })
    end
end

local function search_from(place)
    state, step_at, stop = "search", 0, 1
    field.turns[self.id] = nil
    self:watch()
    hide = nil
    show("#ffc43a", 1.5)
    face(nil)
    pose(nil)
    -- First where they went, then a few places around it.
    local ahead = place + last_way * 2.5
    spots = { place, ahead }
    for i = 1, 3 do
        local a = math.random() * 6.283
        spots[i + 2] = ahead + vec(math.sin(a), 0, math.cos(a)) * (3 + math.random() * 5)
    end
end

local function look_around()
    -- Turns to one side and then the other while it stands.
    local a = math.rad(self.rotation.y) + math.sin(time() * 1.3 + self.id) * 0.9
    return self.feet + vec(math.sin(a), 0, math.cos(a)) * 3
end

local function guard()
    if team == "player" and player.exists then
        -- Keeps up with them, however fast they are.
        local quick = vector.magnitude(flat(player.velocity))
        return self:walk_to(player, { speed = if far(player.position, self.feet) > 4.5 then math.max(run, quick * 1.2) else math.max(2.6, quick), near = 2.6 })
    end
    local list = set.patrol
    local slow = math.min(run, 1.5)
    if list and #list > 0 then
        local p = list[stop]
        local place = vec(p[1], p[2], p[3])
        self:walk_to(place, { speed = slow })
        if self.walking ~= "walking" and time() > step_at then
            if step_at > 0 or self.walking == "stuck" then stop = stop % #list + 1 end
            step_at = if step_at > 0 then 0 else time() + (set.waits or 1.5)
        end
    elseif roams > 0 then
        if time() > step_at and self.walking ~= "walking" then
            step_at = time() + 2 + math.random() * 4
            local a = math.random() * 6.283
            self:walk_to(home + vec(math.sin(a), 0, math.cos(a)) * roams * math.sqrt(math.random()), { speed = slow })
        end
    elseif far(self.feet, home) > 0.5 then
        self:walk_to(home, { speed = slow })
    end
end

-- Looks around ten times a second. What takes many steps, such as walking, the engine does by itself.
function think()
    local here, now = self.feet, time()
    field.all[self.id].target = target
    if now < hurt_until or now < busy then return end
    -- Whoever can be seen, and how clearly.
    local list, best = foes(), nil
    local wide = if state == "fight" or state == "search" then 250 else angle
    for _, who in list do
        if far(feet_of(who), here) > sees * 1.3 then break end
        if self:sees(who, { far = if state == "fight" then sees * 1.3 else sees, angle = wide }) then
            best = who
            break
        end
    end
    if best then
        local gap = far(feet_of(best), here)
        notice += 0.1 * (0.6 + 0.9 * skill) * (if gap < 4 then 12 else 1 + 4 * (1 - gap / sees))
        if state == "fight" or state == "search" or notice >= 1 or team == "player" then
            if best ~= target and state == "fight" and target and alive(target) and now - seen_at < 1 and far(feet_of(target), here) < gap * 1.4 then best = target end
            if target == best and last then last_way = last_way * 0.7 + (feet_of(best) - last) * 0.3 * 10 end
            find(best, true)
        elseif state ~= "look" and notice > 0.35 then
            state, last, step_at = "look", feet_of(best), now + 1.5
            self:stop_walking()
            self:watch(last)
            show("#ffc43a", 2)
        end
    else
        notice = math.max(notice - 0.03, 0)
        -- Somebody who runs is heard, also through walls and from behind.
        if state ~= "fight" and team ~= "player" and player.exists and player.on_ground then
            local speed = vector.magnitude(flat(player.velocity))
            if speed > 3.5 and far(player.position, here) < hears * math.min(speed / 7, 1.2) and math.abs(player.position.y - here.y) < 4 and now > step_at - 1 then
                state, last, step_at = "look", player.position, now + 1.8
                self:stop_walking()
                self:watch(last)
                show("#ffc43a", 2)
            end
        end
    end

    if state == "fight" then
        if not target or not alive(target) then return calm("home") end
        if far(here, home) > leash and team ~= "player" then return calm("home") end
        local gap, clear = far(feet_of(target), here), now - seen_at < 0.15
        if not clear and now - seen_at > 0.8 and not (hide and now - seen_at < 6) then
            -- Out of sight: to where they were last.
            self:watch()
            self:walk_to(last, { speed = run })
            if now - seen_at > 1.2 and (self.walking ~= "walking" or now - seen_at > 7) then
                target = nil
                search_from(last)
            end
            return
        end
        if math.abs(feet_of(target).y - here.y) > 2.5 then clear = clear and kind == "caster" end
        -- Badly hurt: once behind something, to catch breath.
        if not ran and health < full * (set.courage or 0.25) and kind ~= "brute" then
            ran = true
            hide, hidden = self:find_cover(target, { far = 16 }), false
            ready_at = now + 4
        end
        if kind == "caster" then
            fight_far(gap, clear)
        elseif hide then
            self:walk_to(hide.hide, { speed = run })
            if now > ready_at or self.walking ~= "walking" and gap < 4 then hide = nil end
        else
            fight_near(gap, clear)
        end
    elseif state == "look" then
        if now > step_at then
            self:watch()
            self:walk_to(last, { speed = math.min(run, 2) })
            if self.walking ~= "walking" and now > step_at + 0.5 then search_from(last) end
        end
    elseif state == "search" then
        if stop > #spots then return calm("home") end
        self:walk_to(spots[stop], { speed = run * 0.6, near = 0.6 })
        if self.walking ~= "walking" then
            if step_at == 0 then step_at = now + 1.1 end
            self:watch(look_around())
            if now > step_at then
                stop, step_at = stop + 1, 0
                self:watch()
            end
        end
    elseif state == "home" then
        stop = 1
        if set.patrol or roams > 0 or team == "player" then state, step_at = "guard", 0 return end
        self:walk_to(home, { speed = math.min(run, 2) })
        if self.walking ~= "walking" then
            self:watch(facing)
            state = "guard"
        end
    else
        guard()
    end
end

local function beaten(from)
    state = "beaten"
    field.all[self.id], field.turns[self.id] = nil, nil
    self:stop_walking()
    self:watch()
    self.solid = false
    if mark then mark:destroy() mark = nil end
    if pips then for _, p in pips do p:destroy() end pips = nil end
    if ball then ball:destroy() lamp:destroy() ball_way = nil end
    face("closed")
    sound("punch", { at = self.position, pitch = 0.7 })
    burst(self.position, { count = 26, speed = 5, color = color })
    -- A body that falls by itself where the figure has the bones for it.
    local push = if from then unit(flat(self.feet - from)) * 4 + vec(0, 1.5, 0) else vec(0, 1, 0)
    local long = if pcall(function() self:fall(push) end) then 1.6 else play({ "defeat", "death", "die", "dead" }, { hold = true })
    if team == "enemy" then
        field.left -= 1
        send("enemies_left", field.left)
    end
    send("beaten", 1)
    after(if long > 0 then long + 2 else 0.1, function()
        burst(self.feet + vec(0, 0.3, 0), { count = 20, speed = 2, color = color })
        self:destroy()
    end)
end

local function struck(much, from, by)
    if state == "beaten" or by == team then return end
    -- Whoever hasn't noticed anything is hit twice as hard.
    if state ~= "fight" and by == "player" then much *= 2 end
    health -= much
    burst(self.position + vec(0, tall * 0.15, 0), { count = 12, speed = 4, color = color })
    sound("punch", { at = self.position, pitch = 1.2, volume = 0.9 })
    if health <= 0 then return beaten(from) end
    show_health()
    if from then self:shove(unit(flat(self.feet - from)) * (if kind == "brute" then 1.5 else 5)) end
    -- A brute goes on with its blow.
    if kind ~= "brute" or much > full * 0.3 then
        local now = time()
        if now > hurt_until + 0.8 then
            hurt_until = now + 0.45
            busy = 0
            self:stop_walking()
            play({ "hurt", "hit" }, { speed = 1.5 })
        end
    end
    if kind == "caster" then hide, hidden = nil, false end
    local who = if by == "player" and player.exists then player else foes()[1]
    if who and state ~= "fight" then find(who, true) end
end

on("hit", function(h)
    if h.object == self.id then struck(h.damage or 20, h.from, h.by) end
end)
on("spell_hit", function(h)
    if team ~= "player" and (h.object == self or far(h.position, self.feet) < 1.6 and math.abs(h.position.y - self.position.y) < 2) and h.caster ~= self.id then struck(35, h.position, "player") end
end)
on("alarm", function(a)
    if a.from == self.id or a.team ~= team or state == "fight" or state == "beaten" or far(a.at, self.feet) > 16 then return end
    if a.target and alive(a.target) then find(a.target, false) end
end)
on("noise", function(n)
    if team == "player" or state == "fight" or state == "beaten" or far(n.position, self.feet) > (n.loud or 12) then return end
    state, last, step_at = "look", n.position, time() + 0.6
    self:watch(last)
    show("#ffc43a", 2)
end)
on("cutscene_start", function()
    still = true
    self:stop_walking()
end)
on("cutscene_end", function() still = false end)
-- Quick ones jump back when the player strikes.
on("swing", function(s)
    if kind == "scout" and state == "fight" and time() > math.max(busy, hurt_until) and far(s.from, self.feet) < 3.2 and math.random() < 0.25 + 0.6 * skill then
        busy = time() + 0.5
        play({ "dodge" }, { speed = 1.6 })
        self:shove(unit(flat(self.feet - s.from)) * 8)
    end
end)

function start()
    field.all[self.id] = { who = self, team = team }
    self:watch()
    if team == "enemy" then
        field.left += 1
        send("enemies_left", field.left)
    end
    if team ~= "player" then send("danger") end
    local turn = math.rad(self.rotation.y)
    facing = home + vec(math.sin(turn), 0, math.cos(turn)) * 4
    -- Not everybody thinks in the same step.
    after(0.1 + (self.id % 12) / 120, function()
        local wait = 0
        every(0.1, function()
            if state == "beaten" or still then return end
            wait -= 1
            if wait > 0 then return end
            think()
            -- Far from everything, only now and then.
            if state == "guard" and player.exists and far(player.position, self.feet) > 70 then wait = 10 end
        end)
    end)
end

function update(dt)
    if ball_way then fly(dt) end
    if mark and mark.visible then
        if time() > mark_until then
            mark.visible = false
        else
            mark.position = self.feet + vec(0, tall + 0.33 + math.sin(time() * 6) * 0.03, 0)
            mark.rotation = vec(0, time() * 200 % 360, 0)
        end
    end
    if pips and pips_until > 0 then
        if time() > pips_until then
            pips_until = 0
            for _, p in pips do p.visible = false end
        else
            local d = camera.direction
            local side = unit(vec(-d.z, 0, d.x))
            for i, p in pips do p.position = self.feet + vec(0, tall + 0.14, 0) + side * (i - 3) * 0.11 end
        end
    end
    -- For tools and other scripts.
    set.state, set.left = state, health
end

-- For saved games. What it is in the middle of is over then, and the rest goes on.
function saving()
    return { health = health, home = home, facing = facing, beaten = state == "beaten", stop = stop, ran = ran, mark = mark, pips = pips, ball = ball, lamp = lamp }
end
function loaded(s)
    if not s then return end
    field = player.data.field or { all = {}, turns = {}, left = 0 }
    player.data.field = field
    health, home, facing, stop, ran, mark, pips, ball, lamp = s.health, s.home, s.facing, s.stop, s.ran, s.mark, s.pips, s.ball, s.lamp
    if ball then ball.visible, lamp.light = false, 0 end
    if s.beaten then
        state = "beaten"
        return self:destroy()
    end
    field.all[self.id] = { who = self, team = team }
    busy, hurt_until, hide = 0, 0, nil
    calm("home")
    mark_until, pips_until = 0, 1
end
