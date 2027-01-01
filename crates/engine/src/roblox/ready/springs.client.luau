-- Springs: everything with the tag Spring throws the player up. It runs on the player's device, because that moves the body.
-- Attributes: Power (90 studs a second, which goes about 20 studs high with the usual gravity).
local Players = game:GetService("Players")
local Tags = game:GetService("CollectionService")
local player = Players.LocalPlayer

local function prepare(spring)
	local ready = true
	local function listen(part)
		if not part:IsA("BasePart") then
			return
		end
		part.Touched:Connect(function(hit)
			local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
			if not root or not ready or not hit:IsDescendantOf(player.Character) then
				return
			end
			ready = false
			local speed = root.AssemblyLinearVelocity
			root.AssemblyLinearVelocity = Vector3.new(speed.X, spring:GetAttribute("Power") or 90, speed.Z)
			task.wait(0.3)
			ready = true
		end)
	end
	listen(spring)
	for _, part in spring:GetDescendants() do
		listen(part)
	end
end

for _, spring in Tags:GetTagged("Spring") do
	prepare(spring)
end
Tags:GetInstanceAddedSignal("Spring"):Connect(prepare)
