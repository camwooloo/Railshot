-- Shows the stamina of a player with fast movement, for a whole scene. The display is hud-stamina, and a screen of that name in the project takes its place.
-- It hides by itself a moment after everything is back. Set player.data.stamina_stays to keep it.
local last, full = -1, 0

menu.show("hud-stamina", { stamina = player.stamina, max_stamina = player.max_stamina, stamina_used = false })

function update(dt)
    local now, most = player.stamina, player.max_stamina
    full = if now >= most then full + dt else 0
    -- In steps that can be seen, so that nothing is painted for nothing.
    local step = math.floor(now * 40) / 40
    if step ~= last then
        last = step
        menu.set { stamina = step, max_stamina = most }
    end
    menu.set("stamina_used", most > 0 and (full < 1.2 or player.data.stamina_stays == true))
end
