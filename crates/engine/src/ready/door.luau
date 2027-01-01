-- A door that slides away when the player comes near.
-- Settings in data: key (needs that key), to ({0, 3.2, 0}, how far it moves), near (2.6 m), stays (true: never closes again).
local home = self.position
local to = self.data.to or { 0, 3.2, 0 }
local open, way, told = false, 0, -10

function update(dt)
    local gap = player.position + vec(0, 1, 0) - home
    local near = vector.magnitude(vec(gap.x, 0, gap.z)) < (self.data.near or 2.6)
    local want = open
    if near and not open then
        local key = self.data.key
        if not key or player.data.keys and player.data.keys[key] then
            want = true
        elseif time() - told > 2.5 then
            told = time()
            sound("cancel", { at = home })
            send("say", { words = "Locked. Find the key", seconds = 2 })
        end
    elseif not near and open and not self.data.stays and not self.data.key then
        want = false
    end
    if want ~= open then
        open = want
        sound(if self.data.key and open then "unlock" else "door", { at = home })
    end
    local goal = if open then 1 else 0
    if way ~= goal then
        way = if goal > way then math.min(way + dt * 1.4, 1) else math.max(way - dt * 1.4, 0)
        local k = way * way * (3 - 2 * way)
        self.position = home + vec(to[1], to[2], to[3]) * k
    end
end

function saving() return { open = open, way = way } end
function loaded(s)
    if s then open, way = s.open, s.way end
end
