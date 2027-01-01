-- The end of a course: who touches something with the tag Goal has won, gets a point for it and starts again a little later.
-- Attributes: Words ("You made it!"), Stat ("Wins", "" for none), Again (4 seconds until the player is back at the start, 0 to stay).
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Tags = game:GetService("CollectionService")

local message = Storage:FindFirstChild("Message") or Instance.new("RemoteEvent")
message.Name = "Message"
message.Parent = Storage

local function win(player, name)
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
	value.Value += 1
end

local done = {}
local function prepare(goal)
	local function listen(part)
		if not part:IsA("BasePart") then
			return
		end
		part.Touched:Connect(function(hit)
			local body = hit:FindFirstAncestorOfClass("Model")
			local player = body and Players:GetPlayerFromCharacter(body)
			if not player or done[player] then
				return
			end
			done[player] = true
			message:FireClient(player, goal:GetAttribute("Words") or "You made it!", 4)
			local stat = goal:GetAttribute("Stat") or "Wins"
			if stat ~= "" then
				win(player, stat)
			end
			local again = goal:GetAttribute("Again") or 4
			if again > 0 then
				task.wait(again)
				-- From the very beginning, and not from the last checkpoint.
				player:SetAttribute("Checkpoint", nil)
				local stage = player:FindFirstChild("leaderstats") and player.leaderstats:FindFirstChild("Stage")
				if stage then
					stage.Value = 0
				end
				player:LoadCharacter()
			else
				task.wait(3)
			end
			done[player] = nil
		end)
	end
	listen(goal)
	for _, part in goal:GetDescendants() do
		listen(part)
	end
end
for _, goal in Tags:GetTagged("Goal") do
	prepare(goal)
end
Tags:GetInstanceAddedSignal("Goal"):Connect(prepare)
Players.PlayerRemoving:Connect(function(player)
	done[player] = nil
end)
