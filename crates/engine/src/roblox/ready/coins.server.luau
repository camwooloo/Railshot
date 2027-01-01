-- Things to collect: everything with the tag Coin gives points to the player who touches it, and comes back later.
-- Attributes: Value (1), Stat ("Coins", the name of the points on the leaderboard), Back (15 seconds until it is there again, 0 for never).
local Players = game:GetService("Players")
local Tags = game:GetService("CollectionService")

local function points(player, name)
	local stats = player:FindFirstChild("leaderstats")
	if not stats then
		stats = Instance.new("Folder")
		stats.Name = "leaderstats"
		stats.Parent = player
	end
	local value = stats:FindFirstChild(name)
	if not value then
		value = Instance.new("IntValue")
		value.Name = name
		value.Parent = stats
	end
	return value
end

-- A coin may be one part or a model of several.
local function parts_of(thing)
	local parts = {}
	if thing:IsA("BasePart") then
		table.insert(parts, thing)
	end
	for _, inside in thing:GetDescendants() do
		if inside:IsA("BasePart") then
			table.insert(parts, inside)
		end
	end
	return parts
end

local function sparkle(at)
	local place = Instance.new("Part")
	place.Size = Vector3.new(1, 1, 1)
	place.Transparency = 1
	place.Anchored, place.CanCollide, place.CanTouch = true, false, false
	place.Position = at
	local sparks = Instance.new("ParticleEmitter")
	sparks.Rate = 0
	sparks.Lifetime = NumberRange.new(0.3, 0.7)
	sparks.Speed = NumberRange.new(6, 12)
	sparks.SpreadAngle = Vector2.new(180, 180)
	sparks.Color = ColorSequence.new(Color3.fromRGB(255, 214, 92))
	sparks.LightEmission = 1
	sparks.Parent = place
	local ping = Instance.new("Sound")
	ping.SoundId = "rbxasset://sounds/electronicpingshort.wav"
	ping.PlaybackSpeed = 1.3 + math.random() * 0.2
	ping.Volume = 0.4
	ping.Parent = place
	place.Parent = workspace
	sparks:Emit(14)
	ping:Play()
	game:GetService("Debris"):AddItem(place, 2)
end

local function prepare(coin)
	local parts = parts_of(coin)
	local looks = {}
	local there = true
	for _, part in parts do
		part.Anchored, part.CanCollide = true, false
		looks[part] = part.Transparency
		part.Touched:Connect(function(hit)
			local body = hit:FindFirstAncestorOfClass("Model")
			local player = body and Players:GetPlayerFromCharacter(body)
			if not player or not there then
				return
			end
			there = false
			points(player, coin:GetAttribute("Stat") or "Coins").Value += coin:GetAttribute("Value") or 1
			sparkle(coin:GetPivot().Position)
			for _, other in parts do
				other.Transparency = 1
			end
			local back = coin:GetAttribute("Back") or 15
			if back <= 0 then
				coin:Destroy()
				return
			end
			task.delay(back, function()
				for other, before in looks do
					other.Transparency = before
				end
				there = true
			end)
		end)
	end
end

for _, coin in Tags:GetTagged("Coin") do
	prepare(coin)
end
Tags:GetInstanceAddedSignal("Coin"):Connect(prepare)

local function join(player)
	local first = Tags:GetTagged("Coin")[1]
	if first then
		points(player, first:GetAttribute("Stat") or "Coins")
	end
end
Players.PlayerAdded:Connect(join)
for _, player in Players:GetPlayers() do
	join(player)
end
