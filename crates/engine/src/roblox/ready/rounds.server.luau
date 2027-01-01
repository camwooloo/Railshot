-- Rounds on falling tiles: everybody waits at the spawn, is taken to the parts with the tag Arena, and who falls is out.
-- Tags: Tile (falls after a step), Arena (where players appear), Out (touching it puts a player out, usually a large part below). The settings are the numbers at the top.
local PAUSE = 8 -- Seconds between rounds.
local LONGEST = 120 -- Seconds that a round takes at most.
local HOLDS = 0.45 -- Seconds that a tile lasts after the first step.

local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Tags = game:GetService("CollectionService")
local TweenService = game:GetService("TweenService")

local message = Storage:FindFirstChild("Message") or Instance.new("RemoteEvent")
message.Name = "Message"
message.Parent = Storage

local playing = {} -- Who is still in the round.
local on = false
local homes = {}

local function wins(player)
	local stats = player:FindFirstChild("leaderstats")
	if not stats then
		stats = Instance.new("Folder")
		stats.Name = "leaderstats"
		stats.Parent = player
	end
	local value = stats:FindFirstChild("Wins")
	if not value then
		value = Instance.new("IntValue")
		value.Name = "Wins"
		value.Parent = stats
	end
	return value
end
Players.PlayerAdded:Connect(wins)
for _, player in Players:GetPlayers() do
	wins(player)
end

local function count()
	local n = 0
	for _ in playing do
		n += 1
	end
	return n
end
local function out(player)
	if playing[player] then
		playing[player] = nil
		message:FireClient(player, "You are out")
		player:LoadCharacter()
	end
end
local function player_of(hit)
	local body = hit:FindFirstAncestorOfClass("Model")
	return body and Players:GetPlayerFromCharacter(body)
end

for _, tile in Tags:GetTagged("Tile") do
	homes[tile] = { tile.CFrame, tile.Color }
end
local function fall(tile)
	tile:SetAttribute("Falling", true)
	tile.Color = Color3.fromRGB(255, 120, 70)
	task.wait(HOLDS)
	if not on then
		return
	end
	tile.CanCollide = false
	TweenService:Create(tile, TweenInfo.new(0.7, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { CFrame = tile.CFrame - Vector3.new(0, 30, 0), Transparency = 1 }):Play()
end
-- Somebody who stands still touches nothing new, so the ground below everybody is looked at again and again.
local function look_down()
	local params = RaycastParams.new()
	params.FilterType = Enum.RaycastFilterType.Include
	params.FilterDescendantsInstances = Tags:GetTagged("Tile")
	for player in playing do
		local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
		if root then
			for _, side in { Vector3.zero, Vector3.new(0.9, 0, 0), Vector3.new(-0.9, 0, 0), Vector3.new(0, 0, 0.9), Vector3.new(0, 0, -0.9) } do
				local hit = workspace:Raycast(root.Position + side, Vector3.new(0, -4, 0), params)
				if hit and not hit.Instance:GetAttribute("Falling") then
					task.spawn(fall, hit.Instance)
				end
			end
		end
	end
end
for _, part in Tags:GetTagged("Out") do
	part.Touched:Connect(function(hit)
		local player = player_of(hit)
		if player then
			out(player)
		end
	end)
end
Players.PlayerRemoving:Connect(function(player)
	playing[player] = nil
end)

local function mend()
	for tile, home in homes do
		tile.CFrame, tile.Color = home[1], home[2]
		tile.Transparency, tile.CanCollide = 0, true
		tile:SetAttribute("Falling", nil)
	end
end

while true do
	mend()
	while #Players:GetPlayers() == 0 do
		task.wait(1)
	end
	for left = PAUSE, 1, -1 do
		if left <= 3 or left == PAUSE then
			message:FireAllClients(`The round begins in {left}`, 1)
		end
		task.wait(1)
	end
	local places = Tags:GetTagged("Arena")
	table.clear(playing)
	for n, player in Players:GetPlayers() do
		local body = player.Character
		if body and body:FindFirstChildOfClass("Humanoid") and body.Humanoid.Health > 0 and #places > 0 then
			playing[player] = true
			body:PivotTo(places[(n - 1) % #places + 1].CFrame + Vector3.new(0, 4, 0))
			body.Humanoid.Died:Once(function()
				playing[player] = nil
			end)
		end
	end
	local alone = count() <= 1
	message:FireAllClients("Keep moving!")
	task.wait(1.5)
	on = true
	local began = os.clock()
	-- With others, the last one wins. Somebody alone plays for time.
	while count() > (if alone then 0 else 1) and os.clock() - began < LONGEST do
		look_down()
		task.wait(0.1)
	end
	on = false
	local seconds = math.floor(os.clock() - began)
	local names = {}
	for player in playing do
		table.insert(names, player.DisplayName)
		wins(player).Value += 1
		player:LoadCharacter()
	end
	message:FireAllClients(if #names > 0 then `{table.concat(names, ", ")} won!` else `The round lasted {seconds} seconds`, 3)
	table.clear(playing)
	task.wait(3)
end
