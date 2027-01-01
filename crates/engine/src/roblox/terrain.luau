-- Makes the terrain when a server starts, from the heights that lie in the StringValues inside this script.
-- It was written by Railshot. Change the land there and export again, rather than changing anything here.
local Players = game:GetService("Players")
-- Nobody appears before there is ground to stand on.
Players.CharacterAutoLoads = false

local across = script:GetAttribute("Across")
local lowest = script:GetAttribute("Lowest")
local kinds = {}
for _, name in string.split(script:GetAttribute("Kinds"), ",") do
	table.insert(kinds, Enum.Material[name])
end

-- Three bytes for each cell: the height in eighths of a stud above the lowest place, and the kind of ground.
local letters = {}
local alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
for i = 1, #alphabet do
	letters[string.byte(alphabet, i)] = i - 1
end
local data = buffer.create(across * across * 3)
local at = 0
local left, bits = 0, 0
local piece = 1
while script:FindFirstChild("Land" .. piece) do
	local text = script["Land" .. piece].Value
	for i = 1, #text do
		local v = letters[string.byte(text, i)]
		if v then
			left = bit32.bor(bit32.lshift(left, 6), v)
			bits += 6
			if bits >= 8 then
				bits -= 8
				if at < buffer.len(data) then
					buffer.writeu8(data, at, bit32.band(bit32.rshift(left, bits), 255))
				end
				at += 1
				left = bit32.band(left, bit32.lshift(1, bits) - 1)
			end
		end
	end
	piece += 1
	task.wait()
end

local function cell(x, z)
	local i = (z * across + x) * 3
	return lowest + buffer.readu16(data, i) / 8, kinds[buffer.readu8(data, i + 2) + 1]
end

local SIDE, TILE, DEEP = 4, 32, 12
local half = across / 2
local air = Enum.Material.Air
for tz = 0, across - 1, TILE do
	for tx = 0, across - 1, TILE do
		local low, high = math.huge, -math.huge
		for z = tz, tz + TILE - 1 do
			for x = tx, tx + TILE - 1 do
				local h = cell(x, z)
				low, high = math.min(low, h), math.max(high, h)
			end
		end
		local bottom = math.floor((low - DEEP) / SIDE)
		local top = math.max(math.ceil(high / SIDE), bottom + 1)
		local stuff, filled = {}, {}
		for x = 1, TILE do
			local a, b = {}, {}
			for y = 1, top - bottom do
				a[y], b[y] = table.create(TILE, air), table.create(TILE, 0)
			end
			for z = 1, TILE do
				local h, kind = cell(tx + x - 1, tz + z - 1)
				for y = 1, top - bottom do
					local part = math.clamp((h - (bottom + y - 1) * SIDE) / SIDE, 0, 1)
					if part > 0 then
						a[y][z], b[y][z] = kind, part
					end
				end
			end
			stuff[x], filled[x] = a, b
		end
		local corner = Vector3.new((tx - half) * SIDE, bottom * SIDE, (tz - half) * SIDE)
		local size = Vector3.new(TILE, top - bottom, TILE) * SIDE
		workspace.Terrain:WriteVoxels(Region3.new(corner, corner + size), SIDE, stuff, filled)
	end
	task.wait()
end

Players.CharacterAutoLoads = true
for _, player in Players:GetPlayers() do
	task.spawn(player.LoadCharacter, player)
end
