-- Moves every character with the motions of the game: those named Idle, Walk, Run, Jump and Fall by themselves, and others when motions.module plays them.
-- It works for players and for everybody else with a Humanoid. Attributes on a character: Motion (the name of a motion to play), Motions (false leaves it alone).
local RunService = game:GetService("RunService")
local Motions = require(game:GetService("ReplicatedStorage"):WaitForChild("motions"))

local FAR = 250
local bodies = {}

-- The joints that move each part, whichever kind this character has.
local function joints(body)
	local found = {}
	for _, j in body.character:GetDescendants() do
		if j:IsA("Motor6D") and j.Part1 then
			found[j.Part1.Name] = { joint = j, rest = j.C0.Rotation }
		elseif j:IsA("AnimationConstraint") and j.Attachment0 and j.Attachment1 then
			found[j.Attachment1.Parent.Name] = { joint = j, rest = j.Attachment0.CFrame.Rotation }
		end
	end
	local all, whole = {}, true
	for i, name in Motions.parts[body.kind] do
		all[i] = found[name]
		whole = whole and found[name] ~= nil
	end
	body.joints, body.whole = all, whole
end

local function add(human)
	local character = human.Parent
	if not human:IsA("Humanoid") or not character or bodies[human] then
		return
	end
	local body = { human = human, character = character, kind = if human.RigType == Enum.HumanoidRigType.R15 then "R15" else "R6", last = {}, from = {}, pose = {}, legs = {}, left = 0, fade = 0.15, clock = 0 }
	bodies[human] = body
	joints(body)
	local function changed()
		if not body.whole then
			joints(body)
		end
	end
	body.links = {
		character.DescendantAdded:Connect(changed),
		character:GetAttributeChangedSignal("Motion"):Connect(function()
			Motions.told(character, character:GetAttribute("Motion"))
		end),
	}
	if character:GetAttribute("Motion") then
		Motions.told(character, character:GetAttribute("Motion"))
	end
end
local function remove(human)
	local body = bodies[human]
	if body then
		for _, link in body.links do
			link:Disconnect()
		end
		Motions.playing[body.character] = nil
		bodies[human] = nil
	end
end
for _, thing in workspace:GetDescendants() do
	if thing:IsA("Humanoid") then
		add(thing)
	end
end
workspace.DescendantAdded:Connect(function(thing)
	if thing:IsA("Humanoid") then
		-- Its joints may come a moment later.
		task.defer(add, thing)
	end
end)
workspace.DescendantRemoving:Connect(function(thing)
	if thing:IsA("Humanoid") then
		remove(thing)
	end
end)

-- Which motion fits how somebody moves, and how fast it has to play.
local function usual(body, root)
	if body.human.Health <= 0 or body.character:GetAttribute("Motions") == false then
		return nil
	end
	local state = body.human:GetState()
	local v = root.AssemblyLinearVelocity
	local scale = if body.kind == "R15" and body.human.HipHeight > 0 then body.human.HipHeight / 2 else 1
	local here = body.character:GetPivot().Position
	-- Whoever is moved by scripts has no speed of their own.
	local moved = if body.here and body.dt > 0 then (here - body.here) / body.dt else Vector3.zero
	body.here = here
	local speed = math.max(Vector3.new(v.X, 0, v.Z).Magnitude, math.min(Vector3.new(moved.X, 0, moved.Z).Magnitude, 60)) / scale
	if state == Enum.HumanoidStateType.Jumping or state == Enum.HumanoidStateType.Freefall then
		local name = if v.Y > 0 then "Jump" else "Fall"
		return if Motions.find(name) then name elseif Motions.find("Jump") then "Jump" else nil, 1
	elseif state ~= Enum.HumanoidStateType.Running and state ~= Enum.HumanoidStateType.RunningNoPhysics and state ~= Enum.HumanoidStateType.Landed and state ~= Enum.HumanoidStateType.None then
		-- Climbing, sitting and swimming stay as Roblox has them.
		return nil
	end
	if speed < 0.5 then
		return if Motions.find("Idle") then "Idle" else nil, 1
	end
	local best, rate, off
	for _, name in { "Walk", "Run" } do
		local m = Motions.find(name)
		if m then
			local own = if m.speed > 0.5 then m.speed else 10
			local far = math.abs(math.log(speed / own))
			if not off or far < off then
				best, rate, off = name, math.clamp(speed / own, 0.3, 3), far
			end
		end
	end
	return best, rate
end

local function move(body, dt)
	local root = body.character:FindFirstChild("HumanoidRootPart")
	if not root or not body.whole or (root.Position - workspace.CurrentCamera.CFrame.Position).Magnitude > FAR then
		return
	end
	body.dt = dt
	local play = Motions.playing[body.character]
	if play and not play.loop and (os.clock() - play.began) * play.speed > play.length then
		Motions.playing[body.character] = nil
		play = nil
	end
	local base, rate = usual(body, root)
	local whole = play and not play.upper
	-- Something else begins: it comes out of the pose that was there.
	local now = (if play then play.name .. play.began .. tostring(play.upper) else "") .. "/" .. (if whole then "" else base or "")
	if now ~= body.now then
		body.now = now
		if base ~= body.base then
			body.base, body.clock = base, 0
		end
		body.fade = if play then play.fade else 0.18
		body.left = body.fade
		for i, j in body.joints do
			body.from[i] = body.last[i] or j.joint.Transform
		end
	end
	body.left = math.max(0, body.left - dt)
	body.clock += dt * (rate or 1)
	local moving = play ~= nil or base ~= nil
	if not moving and body.left <= 0 then
		if next(body.last) then
			table.clear(body.last)
			if not body.human:FindFirstChildOfClass("Animator") then
				for _, j in body.joints do
					j.joint.Transform = CFrame.identity
				end
			end
		end
		return
	end
	local pose, legs
	if play then
		local seconds = (os.clock() - play.began) * play.speed
		pose = Motions.pose(play.name, body.kind, if play.loop then seconds % play.length else seconds, body.pose)
	end
	if base and not whole then
		local m = Motions.find(base)
		legs = Motions.pose(base, body.kind, if m.repeats then body.clock % m.seconds else body.clock, body.legs)
	end
	local k = if body.fade > 0 then 1 - body.left / body.fade else 1
	k = k * k * (3 - 2 * k)
	local scale = if body.kind == "R15" and body.human.HipHeight > 0 then body.human.HipHeight / 2 else 1
	local animated = body.human:FindFirstChildOfClass("Animator") ~= nil
	for i, name in Motions.parts[body.kind] do
		local j = body.joints[i]
		local from_play = pose and (whole or not Motions.legs[name])
		local turn = if from_play then pose[i] elseif legs then legs[i] else nil
		local to
		if turn then
			if i == 1 then
				turn = turn.Rotation + turn.Position * scale
			end
			-- Joints may be turned themselves, as all of an R6 body are.
			to = j.rest:Inverse() * turn * j.rest
		else
			-- Nothing of ours: back to what Roblox's own animations do.
			to = if animated then j.joint.Transform else CFrame.identity
		end
		if k < 1 and body.from[i] then
			to = body.from[i]:Lerp(to, k)
		end
		body.last[i] = to
		j.joint.Transform = to
	end
end

-- After Roblox's own animations and before the parts are moved.
RunService.PreSimulation:Connect(function(dt)
	for _, body in bodies do
		move(body, dt)
	end
end)
