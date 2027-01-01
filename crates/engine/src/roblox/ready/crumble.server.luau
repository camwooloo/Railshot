-- Floors that don't last: everything with the tag Crumble shakes, falls away under the player and comes back later.
-- Attributes: Holds (0.7 seconds), Back (3 seconds).
local Players = game:GetService("Players")
local Tags = game:GetService("CollectionService")
local TweenService = game:GetService("TweenService")

local function prepare(thing)
	if not thing:IsA("BasePart") then
		return
	end
	local home, look = thing.CFrame, thing.Transparency
	local whole = true
	thing.Touched:Connect(function(hit)
		local body = hit:FindFirstAncestorOfClass("Model")
		if not whole or not body or not Players:GetPlayerFromCharacter(body) then
			return
		end
		whole = false
		local holds = thing:GetAttribute("Holds") or 0.7
		TweenService:Create(thing, TweenInfo.new(holds), { Transparency = look + (1 - look) * 0.6 }):Play()
		task.wait(holds)
		thing.CanCollide = false
		TweenService:Create(thing, TweenInfo.new(0.6, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { CFrame = home - Vector3.new(0, 12, 0), Transparency = 1 }):Play()
		task.wait(thing:GetAttribute("Back") or 3)
		thing.CFrame, thing.Transparency, thing.CanCollide = home, look, true
		whole = true
	end)
end

for _, thing in Tags:GetTagged("Crumble") do
	prepare(thing)
end
Tags:GetInstanceAddedSignal("Crumble"):Connect(prepare)
