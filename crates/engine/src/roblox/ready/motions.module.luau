-- Plays the motions that the game has in its setting motions, on every kind of Roblox character, without uploading animations.
-- From another script: local Motions = require(game:GetService("ReplicatedStorage"):WaitForChild("motions")), then Motions.play(character, "Wave") and Motions.stop(character).
-- Options as a third value: speed (1), loop (as the motion is), fade (0.15 seconds), upper (true moves only arms, head and chest, so that the legs walk on).
-- Called on the server everybody sees it. Called in a client script only that player does. It needs motions.client.
local RunService = game:GetService("RunService")
local Motions = {}

local WIDE, STEPS = 12, 92 * 92 - 1
local PARTS = {
	R15 = { "LowerTorso", "UpperTorso", "Head", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot" },
	R6 = { "Torso", "Head", "Left Arm", "Right Arm", "Left Leg", "Right Leg" },
}
local LEGS = { LowerTorso = true, Torso = true, LeftUpperLeg = true, LeftLowerLeg = true, LeftFoot = true, RightUpperLeg = true, RightLowerLeg = true, RightFoot = true, ["Left Leg"] = true, ["Right Leg"] = true }
Motions.parts, Motions.legs = PARTS, LEGS

-- Letters back into numbers: for every picture where the body is, and how each part is turned.
local function read(text, pictures, parts)
	local at = 1
	local function number()
		local a, b = string.byte(text, at, at + 1)
		at += 2
		a, b = if a == 33 then 93 else a, if b == 33 then 93 else b
		return (((a - 35) * 92 + b - 35) / STEPS * 2 - 1)
	end
	local all = table.create(pictures)
	for i = 1, pictures do
		local x, y, z = number() * WIDE, number() * WIDE, number() * WIDE
		local picture = table.create(parts)
		for p = 1, parts do
			local a, b, c, d = number(), number(), number(), number()
			picture[p] = if p == 1 then CFrame.new(x, y, z, a, b, c, d) else CFrame.new(0, 0, 0, a, b, c, d)
		end
		all[i] = picture
	end
	return all
end

local known = {}
-- A motion by its name, or nil when the game has none of that name.
function Motions.find(name)
	local m = known[name]
	if m == nil then
		local module = script:FindFirstChild(name)
		m = if module then table.clone(require(module)) else false
		known[name] = m
	end
	return m or nil
end
function Motions.length(name)
	local m = Motions.find(name)
	return if m then m.seconds else 0
end

-- The pose of a motion at a time, for "R15" or "R6", written into a table.
function Motions.pose(name, kind, seconds, out)
	local m = Motions.find(name)
	local key = "pose" .. kind
	local all = m[key]
	if not all then
		all = read(m[kind], m.pictures, #PARTS[kind])
		m[key] = all
	end
	local at = math.clamp(seconds / m.seconds, 0, 1) * (#all - 1)
	local i = math.min(math.floor(at), #all - 2)
	local a, b = all[i + 1], all[i + 2]
	for p = 1, #a do
		out[p] = a[p]:Lerp(b[p], at - i)
	end
	return out
end

-- What is played right now on this device, for motions.client.
Motions.playing = {}
local count = 0
local function begin(character, name, speed, loop, fade, upper)
	local m = Motions.find(name)
	if not m then
		warn(`There is no motion '{name}' in this game. Add it to the setting motions`)
		return
	end
	if loop == nil then
		loop = m.repeats
	end
	Motions.playing[character] = { name = name, speed = speed or 1, loop = loop, fade = fade or 0.15, upper = upper == true, began = os.clock(), length = m.seconds }
end
function Motions.play(character, name, options)
	local o = options or {}
	if RunService:IsServer() then
		-- The number makes it a new value, also when the same motion is played twice.
		count += 1
		character:SetAttribute("Motion", string.format("%s|%d|%g|%s|%g|%s", name, count, o.speed or 1, if o.loop == nil then "" else tostring(o.loop), o.fade or 0.15, tostring(o.upper == true)))
	else
		begin(character, name, o.speed, o.loop, o.fade, o.upper)
	end
end
function Motions.stop(character)
	if RunService:IsServer() then
		count += 1
		character:SetAttribute("Motion", "|" .. count)
	else
		Motions.playing[character] = nil
	end
end
-- What the server has asked for.
function Motions.told(character, text)
	local name, _, speed, loop, fade, upper = table.unpack(string.split(text or "", "|"))
	if name == nil or name == "" then
		Motions.playing[character] = nil
	else
		begin(character, name, tonumber(speed), if loop == "true" then true elseif loop == "false" then false else nil, tonumber(fade), upper == "true")
	end
end

return Motions
