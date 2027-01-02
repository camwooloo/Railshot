-- A shop for champions: near it the action market (B) opens a list of things that make a champion stronger. Needs the scripts lanes and champion in the scene.
-- Settings in data: team (who may buy here, both if left out), near (5 m), title, and goods, a list of {name, icon, price, about, gives}.
-- gives is a table with any of: health, regen, damage, power, haste, speed, drain, armor, range, and seen from above quick, mana and flow. Apart from health and mana (points), regen and flow (points a second) they are shares: 0.1 is a tenth more.
-- needs = "name of another thing" makes it an improvement of that, and only its price on top is paid. Champions of the computer buy from the same list.
local set = self.data
local GOODS = {
    { name = "Polished brass", icon = "target", price = 400, about = "Shots hurt 12% more", gives = { damage = 0.12 } },
    { name = "Thick coat", icon = "shield", price = 400, about = "90 more health", gives = { health = 90 } },
    { name = "Quick soles", icon = "bolt", price = 400, about = "9% faster on foot", gives = { speed = 0.09 } },
    { name = "Warm broth", icon = "heart", price = 400, about = "Gives back 4 health a second", gives = { regen = 4 } },
    { name = "Spark plug", icon = "spark", price = 400, about = "Abilities are 15% stronger", gives = { power = 0.15 } },
    { name = "Pocket watch", icon = "clock", price = 500, about = "Abilities are ready 10% sooner", gives = { haste = 0.1 } },
    { name = "Night dropper", icon = "drop", price = 900, about = "A seventh of the harm your shots do heals you", gives = { drain = 0.14, damage = 0.06 } },
    { name = "Long lens", icon = "eye", price = 900, about = "Shots fly 25% further and hurt 10% more", gives = { range = 0.25, damage = 0.1 } },
    { name = "Riveted vest", icon = "lock", price = 1100, about = "A tenth less harm, 120 more health", gives = { armor = 0.1, health = 120 } },
    { name = "Furnace heart", icon = "flame", price = 1300, about = "Abilities are 30% stronger and ready 8% sooner", gives = { power = 0.3, haste = 0.08 } },
    { name = "Iron verdict", icon = "gear", price = 1600, about = "Shots hurt 30% more", gives = { damage = 0.3 } },
    { name = "Giant's coat", icon = "crown", price = 1800, about = "350 more health, 6 a second back", gives = { health = 350, regen = 6 } },
}
local goods = set.goods or GOODS
local near = set.near or 5
local said = false

local function you()
    local field, body = player.data.field, player.body
    return field and body and field.all[body.id]
end
local function fits(u) return u and (not set.team or set.team == u.team) end
local function here(u)
    local d = (if player.exists then player.position else u and u.at or self.position) - self.position
    return fits(u) and (u.hidden or vector.magnitude(vec(d.x, 0, d.z)) < near and math.abs(d.y) < 5)
end

-- What is shown: what is there already, what can be paid for.
local function list(u)
    local rows = {}
    for i, g in goods do
        local have = table.find(u.items or {}, g.name) ~= nil
        rows[i] = { number = i, name = g.name, icon = g.icon or "gem", price = g.price, about = g.about or "", have = have, free = not have }
    end
    return rows
end
local function open(u)
    menu.show("market", { title = set.title or "The curio shop", money = math.floor(u.money or 0), goods = list(u), owned = #(u.items or {}) })
    sound("door", { volume = 0.4 })
end

local function buy(u, g)
    if (u.money or 0) < g.price or table.find(u.items, g.name) then return false end
    u.money -= g.price
    table.insert(u.items, g.name)
    u.item_rows = u.item_rows or {}
    table.insert(u.item_rows, { icon = g.icon or "gem", name = g.name })
    for what, much in g.gives or {} do
        u.gives[what] = (u.gives[what] or 0) + much
        if what == "health" then
            u.max += much
            u.health += if u.hidden then 0 else much
        elseif what == "mana" and u.max_mana then
            u.max_mana += much
            u.mana += much
        end
    end
    return true
end

function start()
    if self.data.visitors == false then return end
    every(0.2, function()
        local u = you()
        if not u then return end
        local close = here(u) and not u.hidden
        if close ~= said then
            said = close
            send("hint", if close then { words = `{input.label("market")}  {set.title or "Shop"}` } else {})
        end
    end)
    -- One of the shops of each side also serves those that the computer plays.
    every(2.5, function()
        local field = player.data.field
        for _, u in if field then field.all else {} do
            if u.kind == "champion" and not u.you and fits(u) and u.at and (u.hidden or vector.magnitude(u.at - self.position) < 26) then
                local best = nil
                for i, g in goods do
                    if (u.money or 0) >= g.price and not table.find(u.items, g.name) then
                        local score = math.random() + g.price / 2000
                        if not best or score > best.score then best = { g = g, score = score } end
                    end
                end
                if best then buy(u, best.g) end
            end
        end
    end)
end

local function ask()
    local u = you()
    if u and here(u) then
        open(u)
    elseif u and not player.exists and u.team == set.team then
        send("say", { words = `The shop is at home. {input.label("recall")} takes you there`, seconds = 2 })
    end
end
function update()
    if input.pressed("market") then ask() end
end
on("open_market", ask)

on("buy", function(row)
    local u = you()
    if not u or not here(u) or type(row) ~= "table" or not goods[row.number] then return end
    -- Two shops may be close to each other, and only the one nearby sells.
    if goods[row.number].name ~= row.name then return end
    if buy(u, goods[row.number]) then
        sound("confirm")
        menu.set { money = math.floor(u.money), goods = list(u), owned = #u.items }
    else
        sound("cancel")
    end
end)
