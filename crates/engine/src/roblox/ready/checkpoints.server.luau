-- Places to come back to: who touches something with the tag Checkpoint starts again from there after a fall.
-- Attributes: Stage (its number. With numbers, players only go forward, and the leaderboard shows the stage they have reached).
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Tags = game:GetService("CollectionService")

local message = Storage:FindFirstChild("Message") or Instance.new("RemoteEvent")
message.Name = "Message"
message.Parent = Storage

local numbered = false
for _, place in Tags:GetTagged("Checkpoint") do
	numbered = numbered or place:GetAttribute("Stage") ~= nil
end

local function stage_of(player)
	local stats = player:FindFirstChild("leaderstats")
	if not stats then
		stats = Instance.new("Folder")
		stats.Name = "leaderstats"
		stats.Parent = player
	end
	local stage = stats:FindFirstChild("Stage")
	if not stage then
		stage = Instance.new("IntValue")
		stage.Name = "Stage"
		stage.Parent = stats
	end
	return stage
end

local function reach(player, place)
	local stage = place:GetAttribute("Stage")
	if stage then
		local value = stage_of(player)
		if stage <= value.Value and player:GetAttribute("Checkpoint") then
			return
		end
		value.Value = math.max(value.Value, stage)
	end
	local at = place:GetPivot()
	if player:GetAttribute("Checkpoint") == at then
		return
	end
	player:SetAttribute("Checkpoint", at)
	message:FireClient(player, if stage then `Stage {stage}` else "Checkpoint")
end

local function prepare(place)
	local function listen(part)
		if part:IsA("BasePart") then
			part.Touched:Connect(function(hit)
				local body = hit:FindFirstAncestorOfClass("Model")
				local player = body and Players:GetPlayerFromCharacter(body)
				if player and body.Humanoid.Health > 0 then
					reach(player, place)
				end
			end)
		end
	end
	listen(place)
	for _, part in place:GetDescendants() do
		listen(part)
	end
end
for _, place in Tags:GetTagged("Checkpoint") do
	prepare(place)
end
Tags:GetInstanceAddedSignal("Checkpoint"):Connect(prepare)

local function join(player)
	if numbered then
		stage_of(player)
	end
	player.CharacterAdded:Connect(function(character)
		local at = player:GetAttribute("Checkpoint")
		-- Somebody whose stage was saved goes on from there.
		if not at and numbered then
			for _, place in Tags:GetTagged("Checkpoint") do
				if place:GetAttribute("Stage") == stage_of(player).Value then
					at = place:GetPivot()
				end
			end
		end
		if at then
			character:WaitForChild("HumanoidRootPart")
			-- Roblox puts a new body at its spawn first.
			task.wait()
			character:PivotTo(CFrame.new(at.Position + Vector3.new(0, 4, 0)) * at.Rotation)
		end
	end)
end
Players.PlayerAdded:Connect(join)
for _, player in Players:GetPlayers() do
	join(player)
end
