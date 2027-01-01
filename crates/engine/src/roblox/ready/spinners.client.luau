-- Things that turn for the eye, such as coins and signs: everything with the tag Spinner, and Coins without the attribute Still.
-- Attributes: Speed (a Vector3 of degrees a second around X, Y and Z, 0, 90, 0). It runs on the player's device, so the server has no work with it.
local RunService = game:GetService("RunService")
local Tags = game:GetService("CollectionService")

local turning = {}
local function add(thing)
	if not thing:GetAttribute("Still") and (thing:IsA("BasePart") or thing:IsA("Model")) then
		turning[thing] = thing:GetPivot()
	end
end
for _, tag in { "Spinner", "Coin" } do
	for _, thing in Tags:GetTagged(tag) do
		add(thing)
	end
	Tags:GetInstanceAddedSignal(tag):Connect(add)
	Tags:GetInstanceRemovedSignal(tag):Connect(function(thing)
		turning[thing] = nil
	end)
end

local began = os.clock()
RunService.Heartbeat:Connect(function()
	local seconds = os.clock() - began
	local eye = workspace.CurrentCamera.CFrame.Position
	for thing, home in turning do
		-- What is far away doesn't have to turn.
		if (home.Position - eye).Magnitude < 250 then
			local speed = thing:GetAttribute("Speed") or Vector3.new(0, 90, 0)
			thing:PivotTo(home * CFrame.Angles(math.rad(speed.X * seconds), math.rad(speed.Y * seconds), math.rad(speed.Z * seconds)))
		end
	end
end)
