-- Roblox's kinds of values: CFrame, Color3, UDim2, enums and the others. A Vector3 is Luau's own vector, as on Roblox.
-- Every kind is a table that can't be changed, with the name that `typeof` tells in its metatable.
local host = host
local T = {}

local function kind(name, fields, methods, meta)
	meta = meta or {}
	meta.__type = name
	meta.__index = function(self, key)
		local m = methods[key]
		if m then
			return m
		end
		local f = fields[key]
		if f then
			return f(self)
		end
		error(`{tostring(key)} is not a valid member of {name}`, 2)
	end
	meta.__newindex = function(_, key)
		error(`{tostring(key)} cannot be assigned to`, 2)
	end
	meta.__metatable = "The metatable is locked"
	return meta
end
-- What is inside of a value lies in it under a key that nobody else has. A list of all values would be a lot of work to clear up.
local KEY, META = newproxy(), newproxy()
local function within(o)
	return if type(o) == "table" then rawget(o, KEY) else nil
end
local function make(meta, v)
	return setmetatable({ [KEY] = v, [META] = meta }, meta)
end
local function of(meta)
	return function(v)
		return make(meta, v)
	end
end

function T.typeof(v)
	local t = typeof(v)
	if t == "vector" then
		return "Vector3"
	elseif t == "table" then
		local m = rawget(v, META)
		return m and m.__type or "table"
	end
	return t
end
function T.register(o, meta)
	rawset(o, META, meta)
end
local function num(v, what)
	local n = tonumber(v)
	if not n then
		error(`invalid argument: number expected, got {T.typeof(v)}{what and ` ({what})` or ""}`, 3)
	end
	return n
end

-- Vector3
local V = vector.create
local zero = V(0, 0, 0)
local function unit(v)
	local m = vector.magnitude(v)
	return if m > 0 then v / m else V(0 / 0, 0 / 0, 0 / 0)
end
local vectors = {
	Dot = function(a, b) return vector.dot(a, b) end,
	Cross = function(a, b) return vector.cross(a, b) end,
	Lerp = function(a, b, t) return a + (b - a) * t end,
	Min = function(a, b) return vector.min(a, b) end,
	Max = function(a, b) return vector.max(a, b) end,
	Abs = function(a) return vector.abs(a) end,
	Floor = function(a) return vector.floor(a) end,
	Ceil = function(a) return vector.ceil(a) end,
	Sign = function(a) return vector.sign(a) end,
	FuzzyEq = function(a, b, e) return vector.magnitude(a - b) <= (e or 1e-5) * math.max(1, vector.magnitude(a)) end,
	Angle = function(a, b, axis) return vector.angle(a, b, axis) end,
}
host.vector_meta({
	__type = "Vector3",
	__index = function(v, k)
		if k == "Magnitude" or k == "magnitude" then
			return vector.magnitude(v)
		elseif k == "Unit" or k == "unit" then
			return unit(v)
		end
		local m = vectors[k]
		if m then
			return m
		end
		error(`{tostring(k)} is not a valid member of Vector3`, 2)
	end,
	__tostring = function(v)
		return `{v.x}, {v.y}, {v.z}`
	end,
})
T.Vector3 = table.freeze({
	new = function(x, y, z)
		return V(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0)
	end,
	zero = zero, one = V(1, 1, 1), xAxis = V(1, 0, 0), yAxis = V(0, 1, 0), zAxis = V(0, 0, 1),
	FromNormalId = function(id)
		return T.normal(id)
	end,
	FromAxis = function(a)
		return if a.Name == "X" then V(1, 0, 0) elseif a.Name == "Y" then V(0, 1, 0) else V(0, 0, 1)
	end,
})
local normals = { Right = V(1, 0, 0), Left = V(-1, 0, 0), Top = V(0, 1, 0), Bottom = V(0, -1, 0), Back = V(0, 0, 1), Front = V(0, 0, -1) }
function T.normal(id)
	return normals[id.Name]
end
T.Vector3int16 = T.Vector3

-- CFrame: where something is, and the directions of its right, its top and its back.
local frame
local function cf(p, r, u, b)
	return frame({ p = p, r = r, u = u, b = b })
end
local X, Y, Z = V(1, 0, 0), V(0, 1, 0), V(0, 0, 1)
local function turn(c, v)
	return c.r * v.x + c.u * v.y + c.b * v.z
end
local function back(c, v)
	return V(vector.dot(c.r, v), vector.dot(c.u, v), vector.dot(c.b, v))
end
local function mul(a, b)
	return cf(a.p + turn(a, b.p), turn(a, b.r), turn(a, b.u), turn(a, b.b))
end
local function inverse(c)
	local r, u, b = V(c.r.x, c.u.x, c.b.x), V(c.r.y, c.u.y, c.b.y), V(c.r.z, c.u.z, c.b.z)
	return cf(-back(c, c.p), r, u, b)
end
local function quat(w, x, y, z)
	local n = math.sqrt(w * w + x * x + y * y + z * z)
	w, x, y, z = w / n, x / n, y / n, z / n
	return V(1 - 2 * (y * y + z * z), 2 * (x * y + w * z), 2 * (x * z - w * y)), V(2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)), V(2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y))
end
local function toquat(c)
	local r, u, b = c.r, c.u, c.b
	local t = r.x + u.y + b.z
	if t > 0 then
		local s = math.sqrt(t + 1) * 2
		return s / 4, (u.z - b.y) / s, (b.x - r.z) / s, (r.y - u.x) / s
	elseif r.x > u.y and r.x > b.z then
		local s = math.sqrt(1 + r.x - u.y - b.z) * 2
		return (u.z - b.y) / s, s / 4, (u.x + r.y) / s, (b.x + r.z) / s
	elseif u.y > b.z then
		local s = math.sqrt(1 + u.y - r.x - b.z) * 2
		return (b.x - r.z) / s, (u.x + r.y) / s, s / 4, (b.y + u.z) / s
	end
	local s = math.sqrt(1 + b.z - r.x - u.y) * 2
	return (r.y - u.x) / s, (b.x + r.z) / s, (b.y + u.z) / s, s / 4
end
T.toquat, T.quat = toquat, quat
local function axis(v, a)
	v = unit(v)
	local s = math.sin(a / 2)
	return quat(math.cos(a / 2), v.x * s, v.y * s, v.z * s)
end
local function look(at, to, up)
	local b = at - to
	if vector.magnitude(b) < 1e-6 then
		return cf(at, X, Y, Z)
	end
	b = unit(b)
	local r = vector.cross(up or Y, b)
	if vector.magnitude(r) < 1e-5 then
		r = X
	end
	r = unit(r)
	return cf(at, r, vector.cross(b, r), b)
end
local function angles(x, y, z)
	local a = mul({ p = zero, r = X, u = V(0, math.cos(x), math.sin(x)), b = V(0, -math.sin(x), math.cos(x)) }, { p = zero, r = V(math.cos(y), 0, -math.sin(y)), u = Y, b = V(math.sin(y), 0, math.cos(y)) })
	return mul(within(a), { p = zero, r = V(math.cos(z), math.sin(z), 0), u = V(-math.sin(z), math.cos(z), 0), b = Z })
end
local function yxz(x, y, z)
	local a = mul({ p = zero, r = V(math.cos(y), 0, -math.sin(y)), u = Y, b = V(math.sin(y), 0, math.cos(y)) }, { p = zero, r = X, u = V(0, math.cos(x), math.sin(x)), b = V(0, -math.sin(x), math.cos(x)) })
	return mul(within(a), { p = zero, r = V(math.cos(z), math.sin(z), 0), u = V(-math.sin(z), math.cos(z), 0), b = Z })
end
local function toyxz(c)
	local x = math.asin(math.clamp(-c.b.y, -1, 1))
	if math.abs(c.b.y) > 0.99999 then
		return x, math.atan2(-c.r.z, c.r.x), 0
	end
	return x, math.atan2(c.b.x, c.b.z), math.atan2(c.r.y, c.u.y)
end
local function toxyz(c)
	local y = math.asin(math.clamp(c.b.x, -1, 1))
	if math.abs(c.b.x) > 0.99999 then
		return math.atan2(c.u.z, c.u.y), y, 0
	end
	return math.atan2(-c.b.y, c.b.z), y, math.atan2(-c.u.x, c.r.x)
end
local function slerp(a, b, t)
	local aw, ax, ay, az = toquat(a)
	local bw, bx, by, bz = toquat(b)
	local d = aw * bw + ax * bx + ay * by + az * bz
	if d < 0 then
		bw, bx, by, bz, d = -bw, -bx, -by, -bz, -d
	end
	local p, q = 1 - t, t
	if d < 0.9995 then
		local o = math.acos(d)
		p, q = math.sin(p * o) / math.sin(o), math.sin(q * o) / math.sin(o)
	end
	local r, u, k = quat(aw * p + bw * q, ax * p + bx * q, ay * p + by * q, az * p + bz * q)
	return cf(a.p + (b.p - a.p) * t, r, u, k)
end
local function inner(c)
	local i = within(c)
	if not i or not i.r then
		error(`CFrame expected, got {T.typeof(c)}`, 3)
	end
	return i
end
local function parts(c)
	local i = within(c)
	return i.p.x, i.p.y, i.p.z, i.r.x, i.u.x, i.b.x, i.r.y, i.u.y, i.b.y, i.r.z, i.u.z, i.b.z
end
local function each(f)
	return function(c, ...)
		local out = {}
		for i, v in { ... } do
			out[i] = f(within(c), v)
		end
		return table.unpack(out)
	end
end
local frames = kind("CFrame", {
	Position = function(c) return within(c).p end,
	p = function(c) return within(c).p end,
	X = function(c) return within(c).p.x end,
	Y = function(c) return within(c).p.y end,
	Z = function(c) return within(c).p.z end,
	LookVector = function(c) return -within(c).b end,
	lookVector = function(c) return -within(c).b end,
	RightVector = function(c) return within(c).r end,
	UpVector = function(c) return within(c).u end,
	XVector = function(c) return within(c).r end,
	YVector = function(c) return within(c).u end,
	ZVector = function(c) return within(c).b end,
	Rotation = function(c)
		local i = within(c)
		return cf(zero, i.r, i.u, i.b)
	end,
}, {
	Inverse = function(c) return inverse(inner(c)) end,
	inverse = function(c) return inverse(inner(c)) end,
	ToWorldSpace = function(c, o) return mul(inner(c), inner(o)) end,
	ToObjectSpace = function(c, o) return mul(inner(inverse(inner(c))), inner(o)) end,
	PointToWorldSpace = each(function(c, v) return c.p + turn(c, v) end),
	PointToObjectSpace = each(function(c, v) return back(c, v - c.p) end),
	VectorToWorldSpace = each(turn),
	VectorToObjectSpace = each(back),
	GetComponents = parts,
	components = parts,
	ToEulerAnglesXYZ = function(c) return toxyz(inner(c)) end,
	ToEulerAnglesYXZ = function(c) return toyxz(inner(c)) end,
	ToOrientation = function(c) return toyxz(inner(c)) end,
	ToEulerAngles = function(c, order)
		if order and order.Name ~= "XYZ" then
			return toyxz(inner(c))
		end
		return toxyz(inner(c))
	end,
	ToAxisAngle = function(c)
		local w, x, y, z = toquat(inner(c))
		local a = 2 * math.acos(math.clamp(w, -1, 1))
		local s = math.sqrt(math.max(0, 1 - w * w))
		return if s < 1e-5 then X else V(x / s, y / s, z / s), a
	end,
	Lerp = function(a, b, t) return slerp(inner(a), inner(b), t) end,
	Orthonormalize = function(c) return slerp(inner(c), inner(c), 0) end,
	AngleBetween = function(a, b)
		local w = toquat(inner(mul(inner(inverse(inner(a))), inner(b))))
		return 2 * math.acos(math.clamp(math.abs(w), -1, 1))
	end,
	FuzzyEq = function(a, b, e)
		a, b, e = inner(a), inner(b), e or 1e-5
		return vector.magnitude(a.p - b.p) <= e and vector.magnitude(a.r - b.r) <= e and vector.magnitude(a.u - b.u) <= e
	end,
}, {
	__mul = function(a, b)
		local c = inner(a)
		if typeof(b) == "Vector3" then
			return c.p + turn(c, b)
		end
		return mul(c, inner(b))
	end,
	__add = function(a, v)
		local c = inner(a)
		return cf(c.p + v, c.r, c.u, c.b)
	end,
	__sub = function(a, v)
		local c = inner(a)
		return cf(c.p - v, c.r, c.u, c.b)
	end,
	__eq = function(a, b)
		a, b = within(a), within(b)
		return a.p == b.p and a.r == b.r and a.u == b.u and a.b == b.b
	end,
	__tostring = function(c)
		return table.concat({ parts(c) }, ", ")
	end,
})
frame = of(frames)
T.cf, T.inner = cf, inner
T.CFrame = table.freeze({
	identity = cf(zero, X, Y, Z),
	new = function(...)
		local n = select("#", ...)
		local a, b, c, d, e, f, g, h, i, j, k, l = ...
		if n == 0 then
			return cf(zero, X, Y, Z)
		elseif typeof(a) == "Vector3" then
			if b ~= nil then
				if typeof(b) ~= "Vector3" then
					error(`invalid argument #2 to 'new' (Vector3 expected, got {T.typeof(b)})`, 2)
				end
				return look(a, b)
			end
			return cf(a, X, Y, Z)
		elseif type(a) ~= "number" then
			error(`invalid argument #1 to 'new' (Vector3 expected, got {T.typeof(a)})`, 2)
		end
		local p = V(a, b or 0, c or 0)
		if n <= 3 then
			return cf(p, X, Y, Z)
		elseif n == 7 then
			return cf(p, quat(g, d, e, f))
		elseif n ~= 12 then
			error(`Invalid number of arguments: {n}`, 2)
		end
		return cf(p, V(d, g, j), V(e, h, k), V(f, i, l))
	end,
	Angles = angles,
	fromEulerAnglesXYZ = angles,
	fromEulerAnglesYXZ = yxz,
	fromOrientation = yxz,
	fromEulerAngles = function(x, y, z, order)
		return if order and order.Name ~= "XYZ" then yxz(x, y, z) else angles(x, y, z)
	end,
	fromAxisAngle = function(v, a) return cf(zero, axis(v, a)) end,
	lookAt = look,
	lookAlong = function(at, dir, up) return look(at, at + dir, up) end,
	fromMatrix = function(p, r, u, b) return cf(p, r, u, b or unit(vector.cross(r, u))) end,
	fromRotationBetweenVectors = function(a, b)
		a, b = unit(a), unit(b)
		local c = vector.cross(a, b)
		if vector.magnitude(c) < 1e-6 then
			return if vector.dot(a, b) > 0 then cf(zero, X, Y, Z) else cf(zero, axis(if math.abs(a.x) < 0.9 then vector.cross(a, X) else vector.cross(a, Y), math.pi))
		end
		return cf(zero, axis(c, math.acos(math.clamp(vector.dot(a, b), -1, 1))))
	end,
})

-- Flat things
local v2
local function two(x, y)
	return v2({ x = x, y = y })
end
local vector2s = kind("Vector2", {
	X = function(v) return within(v).x end,
	Y = function(v) return within(v).y end,
	x = function(v) return within(v).x end,
	y = function(v) return within(v).y end,
	Magnitude = function(v) return math.sqrt(within(v).x ^ 2 + within(v).y ^ 2) end,
	Unit = function(v)
		local m = math.sqrt(within(v).x ^ 2 + within(v).y ^ 2)
		return two(within(v).x / m, within(v).y / m)
	end,
}, {
	Dot = function(a, b) return a.X * b.X + a.Y * b.Y end,
	Cross = function(a, b) return a.X * b.Y - a.Y * b.X end,
	Lerp = function(a, b, t) return two(a.X + (b.X - a.X) * t, a.Y + (b.Y - a.Y) * t) end,
	Abs = function(a) return two(math.abs(a.X), math.abs(a.Y)) end,
	Floor = function(a) return two(math.floor(a.X), math.floor(a.Y)) end,
	Ceil = function(a) return two(math.ceil(a.X), math.ceil(a.Y)) end,
	Min = function(a, b) return two(math.min(a.X, b.X), math.min(a.Y, b.Y)) end,
	Max = function(a, b) return two(math.max(a.X, b.X), math.max(a.Y, b.Y)) end,
}, {
	__add = function(a, b) return two(a.X + b.X, a.Y + b.Y) end,
	__sub = function(a, b) return two(a.X - b.X, a.Y - b.Y) end,
	__unm = function(a) return two(-a.X, -a.Y) end,
	__mul = function(a, b)
		if type(a) == "number" then return two(a * b.X, a * b.Y) end
		if type(b) == "number" then return two(a.X * b, a.Y * b) end
		return two(a.X * b.X, a.Y * b.Y)
	end,
	__div = function(a, b)
		if type(a) == "number" then return two(a / b.X, a / b.Y) end
		if type(b) == "number" then return two(a.X / b, a.Y / b) end
		return two(a.X / b.X, a.Y / b.Y)
	end,
	__eq = function(a, b) return a.X == b.X and a.Y == b.Y end,
	__tostring = function(v) return `{v.X}, {v.Y}` end,
})
v2 = of(vector2s)
T.Vector2 = table.freeze({
	new = function(x, y) return two(tonumber(x) or 0, tonumber(y) or 0) end,
	zero = two(0, 0), one = two(1, 1), xAxis = two(1, 0), yAxis = two(0, 1),
})

local ud
local function udim(s, o)
	return ud({ s = s, o = o })
end
ud = of(kind("UDim", { Scale = function(v) return within(v).s end, Offset = function(v) return within(v).o end }, {}, {
	__add = function(a, b) return udim(a.Scale + b.Scale, a.Offset + b.Offset) end,
	__sub = function(a, b) return udim(a.Scale - b.Scale, a.Offset - b.Offset) end,
	__unm = function(a) return udim(-a.Scale, -a.Offset) end,
	__eq = function(a, b) return a.Scale == b.Scale and a.Offset == b.Offset end,
	__tostring = function(v) return `{v.Scale}, {v.Offset}` end,
}))
T.UDim = table.freeze({ new = function(s, o) return udim(s or 0, o or 0) end })
local ud2
local function udim2(a, b, c, d)
	return ud2({ a, b, c, d })
end
ud2 = of(kind("UDim2", {
	X = function(v) return udim(within(v)[1], within(v)[2]) end,
	Y = function(v) return udim(within(v)[3], within(v)[4]) end,
	Width = function(v) return udim(within(v)[1], within(v)[2]) end,
	Height = function(v) return udim(within(v)[3], within(v)[4]) end,
}, {
	Lerp = function(a, b, t)
		a, b = within(a), within(b)
		return udim2(a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t, a[4] + (b[4] - a[4]) * t)
	end,
}, {
	__add = function(a, b)
		a, b = within(a), within(b)
		return udim2(a[1] + b[1], a[2] + b[2], a[3] + b[3], a[4] + b[4])
	end,
	__sub = function(a, b)
		a, b = within(a), within(b)
		return udim2(a[1] - b[1], a[2] - b[2], a[3] - b[3], a[4] - b[4])
	end,
	__eq = function(a, b)
		a, b = within(a), within(b)
		return a[1] == b[1] and a[2] == b[2] and a[3] == b[3] and a[4] == b[4]
	end,
	__tostring = function(v)
		v = within(v)
		return `\{{v[1]}, {v[2]}}, \{{v[3]}, {v[4]}}`
	end,
}))
function T.sides(v)
	return table.unpack(within(v))
end
T.UDim2 = table.freeze({
	new = function(a, b, c, d)
		if a == nil then
			return udim2(0, 0, 0, 0)
		elseif type(a) ~= "number" then
			return udim2(a.Scale, a.Offset, b.Scale, b.Offset)
		end
		return udim2(num(a), num(b or 0), num(c or 0), num(d or 0))
	end,
	fromScale = function(x, y) return udim2(num(x), 0, num(y), 0) end,
	fromOffset = function(x, y) return udim2(0, num(x), 0, num(y)) end,
})
T.Rect = table.freeze({ new = function(a, b, c, d)
	local r = if c then { Min = two(a, b), Max = two(c, d) } else { Min = a, Max = b }
	r.Width, r.Height = r.Max.X - r.Min.X, r.Max.Y - r.Min.Y
	local m = { __type = "Rect" }
	T.register(r, m)
	return table.freeze(r)
end })

-- Colours
local c3
local function rgb(r, g, b)
	return c3({ r, g, b })
end
c3 = of(kind("Color3", {
	R = function(c) return within(c)[1] end,
	G = function(c) return within(c)[2] end,
	B = function(c) return within(c)[3] end,
	r = function(c) return within(c)[1] end,
	g = function(c) return within(c)[2] end,
	b = function(c) return within(c)[3] end,
}, {
	Lerp = function(a, b, t) return rgb(a.R + (b.R - a.R) * t, a.G + (b.G - a.G) * t, a.B + (b.B - a.B) * t) end,
	ToHSV = function(c)
		local r, g, b = c.R, c.G, c.B
		local high, low = math.max(r, g, b), math.min(r, g, b)
		local d = high - low
		local h = 0
		if d > 0 then
			h = if high == r then ((g - b) / d) % 6 elseif high == g then (b - r) / d + 2 else (r - g) / d + 4
		end
		return h / 6, if high > 0 then d / high else 0, high
	end,
	ToHex = function(c)
		return string.format("%02x%02x%02x", math.round(c.R * 255), math.round(c.G * 255), math.round(c.B * 255))
	end,
}, {
	__eq = function(a, b) return a.R == b.R and a.G == b.G and a.B == b.B end,
	__tostring = function(c) return `{c.R}, {c.G}, {c.B}` end,
}))
local function hsv(h, s, v)
	local i = math.floor(h * 6)
	local f = h * 6 - i
	local p, q, t = v * (1 - s), v * (1 - f * s), v * (1 - (1 - f) * s)
	i %= 6
	if i == 0 then return rgb(v, t, p) elseif i == 1 then return rgb(q, v, p) elseif i == 2 then return rgb(p, v, t) elseif i == 3 then return rgb(p, q, v) elseif i == 4 then return rgb(t, p, v) end
	return rgb(v, p, q)
end
T.Color3 = table.freeze({
	new = function(r, g, b) return rgb(r or 0, g or 0, b or 0) end,
	fromRGB = function(r, g, b) return rgb((r or 0) / 255, (g or 0) / 255, (b or 0) / 255) end,
	fromHSV = hsv,
	fromHex = function(text)
		local t = string.gsub(text, "#", "")
		if #t == 3 then
			t = string.gsub(t, "(.)", "%1%1")
		end
		local n = #t == 6 and tonumber(t, 16)
		if not n then
			error("Unable to convert characters to hex value", 2)
		end
		return rgb(bit32.rshift(n, 16) / 255, bit32.band(bit32.rshift(n, 8), 255) / 255, bit32.band(n, 255) / 255)
	end,
})
local bricks
local function brick(i)
	return setmetatable({}, { __index = function(_, k)
		if k == "Color" then return rgb(i[3] / 255, i[4] / 255, i[5] / 255) end
		if k == "Number" then return i[1] end
		if k == "Name" then return i[2] end
		if k == "r" then return i[3] / 255 end
		if k == "g" then return i[4] / 255 end
		if k == "b" then return i[5] / 255 end
		error(`{k} is not a valid member of BrickColor`, 2)
	end, __tostring = function() return i[2] end, __eq = function(a, b) return a.Number == b.Number end, __type = "BrickColor" })
end
local named = {}
local function brick_of(i)
	local b = named[i[1]]
	if not b then
		b = brick(i)
		named[i[1]] = b
		T.register(b, { __type = "BrickColor" })
	end
	return b
end
local function nearest(r, g, b)
	local best, far = nil, math.huge
	for _, i in bricks do
		local d = (i[3] - r * 255) ^ 2 + (i[4] - g * 255) ^ 2 + (i[5] - b * 255) ^ 2
		if d < far then
			best, far = i, d
		end
	end
	return brick_of(best)
end
bricks = host.bricks()
T.BrickColor = table.freeze({
	new = function(a, g, b)
		if T.typeof(a) == "Color3" then
			return nearest(a.R, a.G, a.B)
		elseif g then
			return nearest(a, g, b)
		end
		for _, i in bricks do
			if i[1] == a or i[2] == a then
				return brick_of(i)
			end
		end
		return brick_of(bricks[1])
	end,
	random = function() return brick_of(bricks[math.random(#bricks)]) end,
	Random = function() return brick_of(bricks[math.random(#bricks)]) end,
	White = function() return nearest(0.95, 0.95, 0.95) end,
	Black = function() return nearest(0.1, 0.16, 0.2) end,
	Red = function() return nearest(0.77, 0.16, 0.11) end,
	Green = function() return nearest(0.16, 0.5, 0.28) end,
	Blue = function() return nearest(0.05, 0.41, 0.67) end,
	Yellow = function() return nearest(0.96, 0.8, 0.19) end,
	Gray = function() return nearest(0.64, 0.64, 0.65) end,
})

-- Ranges and lines over time
local function plain(name, fields, text)
	local meta = { __type = name, __tostring = function(v) return text and text(v) or name end }
	return function(v)
		local o = setmetatable(v, nil)
		T.register(o, meta)
		setmetatable(o, { __index = function(_, k) error(`{tostring(k)} is not a valid member of {name}`, 2) end, __tostring = meta.__tostring })
		return table.freeze(o)
	end
end
local range = plain("NumberRange", nil, function(v) return `{v.Min} {v.Max}` end)
T.NumberRange = table.freeze({ new = function(a, b) return range({ Min = a, Max = b or a }) end })
local nkey = plain("NumberSequenceKeypoint")
T.NumberSequenceKeypoint = table.freeze({ new = function(t, v, e) return nkey({ Time = t, Value = v, Envelope = e or 0 }) end })
local nseq = plain("NumberSequence")
T.NumberSequence = table.freeze({ new = function(a, b)
	if type(a) == "table" then
		return nseq({ Keypoints = a })
	end
	return nseq({ Keypoints = { T.NumberSequenceKeypoint.new(0, a), T.NumberSequenceKeypoint.new(1, b or a) } })
end })
local ckey = plain("ColorSequenceKeypoint")
T.ColorSequenceKeypoint = table.freeze({ new = function(t, v) return ckey({ Time = t, Value = v }) end })
local cseq = plain("ColorSequence")
T.ColorSequence = table.freeze({ new = function(a, b)
	if T.typeof(a) == "table" then
		return cseq({ Keypoints = a })
	end
	return cseq({ Keypoints = { T.ColorSequenceKeypoint.new(0, a), T.ColorSequenceKeypoint.new(1, b or a) } })
end })
local ray = plain("Ray")
T.Ray = table.freeze({ new = function(o, d) return ray({ Origin = o, Direction = d, Unit = { Origin = o, Direction = unit(d) } }) end })
local region = plain("Region3")
T.Region3 = table.freeze({ new = function(a, b) return region({ CFrame = cf((a + b) / 2, X, Y, Z), Size = b - a }) end })
local physical = plain("PhysicalProperties")
T.PhysicalProperties = table.freeze({ new = function(d, f, e, fw, ew)
	if type(d) ~= "number" then
		return physical({ Density = 0.7, Friction = 0.3, Elasticity = 0.5, FrictionWeight = 1, ElasticityWeight = 1 })
	end
	return physical({ Density = d, Friction = f or 0.3, Elasticity = e or 0.5, FrictionWeight = fw or 1, ElasticityWeight = ew or 1 })
end })
local font = plain("Font")
local function fonts(family, weight, style)
	return font({ Family = family, Weight = weight or T.Enum.FontWeight.Regular, Style = style or T.Enum.FontStyle.Normal, Bold = weight ~= nil and weight.Value >= 600 })
end
T.Font = table.freeze({
	new = fonts,
	fromEnum = function(e) return fonts(`rbxasset://fonts/families/{e.Name}.json`) end,
	fromName = function(n, w, s) return fonts(`rbxasset://fonts/families/{n}.json`, w, s) end,
	fromId = function(n, w, s) return fonts(`rbxassetid://{n}`, w, s) end,
})
local axes = plain("Axes")
T.Axes = table.freeze({ new = function() return axes({ X = true, Y = true, Z = true }) end })
local faces = plain("Faces")
T.Faces = table.freeze({ new = function(...)
	local f = { Top = false, Bottom = false, Left = false, Right = false, Back = false, Front = false }
	for _, n in { ... } do
		f[n.Name] = true
	end
	return faces(f)
end })

-- Enums
local kinds = {}
local function items(name)
	local e = kinds[name]
	if e ~= nil then
		return e
	end
	local all = host.enum(name)
	if not all then
		kinds[name] = false
		return false
	end
	-- The list of Roblox's names that the engine uses leaves this one out.
	if name == "KeyCode" then
		all.Unknown = 0
	end
	local by, list = {}, {}
	local meta = { __type = "EnumItem", __metatable = "The metatable is locked" }
	local own
	for item, value in all do
		local it = { Name = item, Value = value }
		T.register(it, meta)
		function it.IsA(_, k) return k == name end
		it.EnumType = nil
		by[item] = it
		table.insert(list, it)
	end
	table.sort(list, function(a, b) return a.Value < b.Value end)
	own = setmetatable({}, { __index = function(_, k)
		if k == "GetEnumItems" then
			return function() return table.clone(list) end
		elseif k == "FromName" then
			return function(_, n) return by[n] end
		elseif k == "FromValue" then
			return function(_, v)
				for _, i in list do
					if i.Value == v then return i end
				end
				return nil
			end
		end
		return by[k] or error(`{tostring(k)} is not a valid member of "Enum.{name}"`, 2)
	end, __newindex = function() error("Enums can't be changed", 2) end, __tostring = function() return name end, __iter = function() return next, by end })
	T.register(own, { __type = "Enum" })
	for item, it in by do
		setmetatable(it, { __tostring = function() return `Enum.{name}.{item}` end, __index = function(_, k)
			if k == "EnumType" then return own end
			error(`{tostring(k)} is not a valid member of "Enum.{name}.{item}"`, 2)
		end })
		table.freeze(it)
	end
	kinds[name] = { own = own, by = by, list = list, name = name }
	return kinds[name]
end
T.Enum = setmetatable({}, { __index = function(_, k)
	local e = items(k)
	return if e then e.own else error(`{tostring(k)} is not a valid member of "Enum"`, 2)
end, __newindex = function() error("Enums can't be changed", 2) end })
-- The item for a name, a number or an item, or nil.
function T.item(name, v)
	local e = items(name)
	if not e then
		return nil
	end
	if type(v) == "number" then
		for _, i in e.list do
			if i.Value == v then return i end
		end
		return nil
	elseif type(v) == "string" then
		return e.by[v]
	end
	return if T.typeof(v) == "EnumItem" and e.by[v.Name] == v then v else nil
end

-- The others
local tween = plain("TweenInfo")
T.TweenInfo = table.freeze({ new = function(t, style, dir, count, back_again, wait)
	return tween({ Time = t or 1, EasingStyle = style or T.Enum.EasingStyle.Quad, EasingDirection = dir or T.Enum.EasingDirection.Out, RepeatCount = count or 0, Reverses = back_again or false, DelayTime = wait or 0 })
end })
local function loose(name, usual)
	return table.freeze({ new = function()
		local o = usual()
		T.register(o, { __type = name })
		function o.AddToFilter(self, v)
			local all = table.clone(self.FilterDescendantsInstances)
			for _, i in if T.typeof(v) == "table" then v else { v } do
				table.insert(all, i)
			end
			self.FilterDescendantsInstances = all
		end
		return o
	end })
end
T.RaycastParams = loose("RaycastParams", function()
	return { FilterDescendantsInstances = {}, FilterType = T.Enum.RaycastFilterType.Exclude, IgnoreWater = false, CollisionGroup = "Default", RespectCanCollide = false }
end)
T.OverlapParams = loose("OverlapParams", function()
	return { FilterDescendantsInstances = {}, FilterType = T.Enum.RaycastFilterType.Exclude, MaxParts = 0, CollisionGroup = "Default", RespectCanCollide = false }
end)
T.Random = table.freeze({ new = function(seed)
	local s = (tonumber(seed) or math.random(1, 2 ^ 31 - 1)) % 2147483647
	if s <= 0 then s += 2147483646 end
	local r = {}
	T.register(r, { __type = "Random" })
	local function nxt()
		s = s * 48271 % 2147483647
		return (s - 1) / 2147483646
	end
	for _ = 1, 4 do nxt() end
	function r.NextNumber(_, a, b) return if a then a + (b - a) * nxt() else nxt() end
	function r.NextInteger(_, a, b) return math.min(b, a + math.floor(nxt() * (b - a + 1))) end
	function r.NextUnitVector()
		local z, a = nxt() * 2 - 1, nxt() * math.pi * 2
		local k = math.sqrt(1 - z * z)
		return V(k * math.cos(a), z, k * math.sin(a))
	end
	function r.Shuffle(_, t)
		for i = #t, 2, -1 do
			local j = 1 + math.floor(nxt() * i)
			t[i], t[j] = t[j], t[i]
		end
	end
	function r.Clone() return T.Random.new(s) end
	return r
end })
local stamp = plain("DateTime")
local function when(ms)
	local t = { UnixTimestampMillis = ms, UnixTimestamp = math.floor(ms / 1000) }
	local function parts_of(_, _) return os.date("!*t", t.UnixTimestamp) end
	t.ToIsoDate = function() return os.date("!%Y-%m-%dT%H:%M:%SZ", t.UnixTimestamp) end
	t.ToUniversalTime, t.ToLocalTime = parts_of, parts_of
	return stamp(t)
end
T.DateTime = table.freeze({
	now = function() return when(os.time() * 1000) end,
	fromUnixTimestamp = function(s) return when(s * 1000) end,
	fromUnixTimestampMillis = when,
})
T.PathWaypoint = table.freeze({ new = function(p, a) return plain("PathWaypoint")({ Position = p, Action = a or T.Enum.PathWaypointAction.Walk, Label = "" }) end })

-- A value as the engine gives it, as one of these.
function T.from(raw)
	if type(raw) ~= "table" then
		return raw
	end
	local k = raw.t
	if k == "CFrame" then
		return cf(raw[1], raw[2], raw[3], raw[4])
	elseif k == "Color3" then
		return rgb(raw[1], raw[2], raw[3])
	elseif k == "Enum" then
		return T.item(raw[1], raw[2])
	elseif k == "UDim2" then
		return udim2(raw[1], raw[2], raw[3], raw[4])
	elseif k == "UDim" then
		return udim(raw[1], raw[2])
	elseif k == "Vector2" then
		return two(raw[1], raw[2])
	elseif k == "NumberRange" then
		return T.NumberRange.new(raw[1], raw[2])
	elseif k == "NumberSequence" then
		local keys = {}
		for i = 2, #raw, 2 do
			table.insert(keys, T.NumberSequenceKeypoint.new(raw[i - 1], raw[i]))
		end
		return T.NumberSequence.new(keys)
	elseif k == "ColorSequence" then
		local keys = {}
		for i = 1, #raw, 4 do
			table.insert(keys, T.ColorSequenceKeypoint.new(raw[i], rgb(raw[i + 1], raw[i + 2], raw[i + 3])))
		end
		return T.ColorSequence.new(keys)
	elseif k == "BrickColor" then
		return T.BrickColor.new(raw[1])
	elseif k == "Font" then
		return fonts(raw[1], T.item("FontWeight", raw[2]), nil)
	elseif k == "Rect" then
		return T.Rect.new(raw[1], raw[2], raw[3], raw[4])
	end
	return nil
end
T.unit, T.slerp = unit, slerp
return T
