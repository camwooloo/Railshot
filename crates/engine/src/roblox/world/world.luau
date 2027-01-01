-- A stand-in for Roblox: its instances, services and scheduler, for trying a place out inside of Railshot.
-- Games run here the way they would there, as far as one person playing alone can tell. What can't be stood in for says so in the log.
local host, T = host, types
local typeof_ = T.typeof
local W = { T = T }
local STUDS = 3
local GAME, SPACE

-- Who is running: the server or a player's device, and for which script.
type Context = { side: string, script: any, dead: boolean? }
local SERVER: Context = { side = "server", script = nil }
local CLIENT: Context = { side = "client", script = nil }
local now: Context = SERVER
local clock = 0
W.time = function() return clock end
W.context = function() return now end

local function log(text)
	host.log(text, false)
end
local said = {}
local function once(text)
	if not said[text] then
		said[text] = true
		host.log("warning: " .. text, false)
	end
end
W.once = once

-- Threads

local owner = setmetatable({}, { __mode = "k" })
local depth = 0
local function problem(thread, err)
	local text = tostring(err)
	if not string.find(text, "^[%w_%-%.]+:%d+:") then
		-- Say where in the game it was, when the mistake was found in here.
		for line in string.gmatch(debug.traceback(thread), "[^\n]+") do
			local at = string.match(line, "^([%w_%-%.]+:%d+)")
			if at and not string.find(at, "^railshot") then
				text = `{at}: {string.gsub(text, "^railshot[%w%-]*:%d+: ", "")}`
				break
			end
		end
	end
	host.log(text, true)
end
-- Every thread gets its time anew, so that one endless loop doesn't take the others with it.
local function resume(thread, context, ...)
	if context.dead or coroutine.status(thread) ~= "suspended" then
		return
	end
	if depth >= 60 then
		host.log("Maximum event re-entrancy depth exceeded: an event leads to itself again", true)
		return
	end
	local old = now
	now = context
	owner[thread] = context
	depth += 1
	if depth == 1 then
		host.watch()
	end
	local ok, err = coroutine.resume(thread, ...)
	depth -= 1
	if depth == 0 then
		host.watch()
	end
	now = old
	if not ok then
		problem(thread, err)
	end
end
local function start(f, context, ...)
	local thread = if type(f) == "thread" then f else coroutine.create(f)
	resume(thread, context, ...)
	return thread
end
W.start = start

local waiting = {}
local function later(thread, seconds, context, ...)
	table.insert(waiting, { at = clock + seconds, from = clock, thread = thread, context = context, n = select("#", ...), ... })
end
local cancelled = setmetatable({}, { __mode = "k" })
local function callable(f)
	if type(f) ~= "function" and type(f) ~= "thread" then
		error(`invalid argument #1 (function or thread expected, got {typeof_(f)})`, 3)
	end
end
local function pause(seconds)
	later(coroutine.running(), math.max(0, tonumber(seconds) or 0), now)
	return coroutine.yield()
end
local task = table.freeze({
	wait = pause,
	spawn = function(f, ...)
		callable(f)
		return start(f, now, ...)
	end,
	defer = function(f, ...)
		callable(f)
		local thread = if type(f) == "thread" then f else coroutine.create(f)
		later(thread, -1, now, ...)
		return thread
	end,
	delay = function(s, f, ...)
		callable(f)
		local thread = if type(f) == "thread" then f else coroutine.create(f)
		later(thread, math.max(0, tonumber(s) or 0), now, ...)
		return thread
	end,
	cancel = function(thread)
		if type(thread) ~= "thread" then
			error(`invalid argument #1 to 'cancel' (thread expected, got {typeof_(thread)})`, 2)
		end
		cancelled[thread] = true
		if coroutine.status(thread) == "suspended" then
			pcall(coroutine.close, thread)
		end
	end,
	synchronize = function() end,
	desynchronize = function() end,
})
W.task = task
-- Who waited longest goes on first. What begins to wait meanwhile waits for the next round.
local function wake()
	if #waiting == 0 then
		return
	end
	local due, rest = {}, {}
	for _, w in waiting do
		table.insert(if w.at <= clock then due else rest, w)
	end
	waiting = rest
	for _, w in due do
		if not cancelled[w.thread] then
			if w.n > 0 or w.at < w.from then
				resume(w.thread, w.context, table.unpack(w, 1, w.n))
			else
				resume(w.thread, w.context, clock - w.from)
			end
		end
	end
end

-- Signals

local signals = {}
local hooks = setmetatable({}, { __mode = "k" })
local connection = { __index = function(c, k)
	if k == "Connected" then
		return rawget(c, "on") == true
	elseif k == "Disconnect" or k == "disconnect" then
		return function(self)
			rawset(self, "on", false)
		end
	end
	error(`{tostring(k)} is not a valid member of RBXScriptConnection`, 2)
end, __type = "RBXScriptConnection" }
local function connect(signal, f, one)
	if type(f) ~= "function" then
		error("Attempt to connect failed: Passed value is not a function", 3)
	end
	local c = setmetatable({ on = true, f = f, one = one, context = now }, connection)
	T.register(c, connection)
	local all = hooks[signal]
	table.insert(all, c)
	if all.heard then
		all.heard()
	end
	return c
end
local signal_meta = { __type = "RBXScriptSignal", __index = function(_, k)
	return signals[k] or error(`{tostring(k)} is not a valid member of RBXScriptSignal`, 2)
end, __tostring = function() return "Signal" end }
function signals.Connect(s, f) return connect(s, f) end
function signals.connect(s, f) return connect(s, f) end
function signals.ConnectParallel(s, f) return connect(s, f) end
function signals.Once(s, f) return connect(s, f, true) end
function signals.Wait(s)
	local thread, context = coroutine.running(), now
	local c
	c = connect(s, function(...)
		if coroutine.status(thread) == "suspended" then
			resume(thread, context, ...)
		end
	end, true)
	return coroutine.yield()
end
signals.wait = signals.Wait
local function signal(heard)
	local s = setmetatable({}, signal_meta)
	T.register(s, signal_meta)
	hooks[s] = { heard = heard }
	return s
end
local function fire(s, ...)
	local all = hooks[s]
	local n = #all
	if n == 0 then
		return
	end
	local gone = false
	for i = 1, n do
		local c = all[i]
		if c and rawget(c, "on") and not c.context.dead then
			if rawget(c, "one") then
				rawset(c, "on", false)
			end
			start(c.f, c.context, ...)
		end
		gone = gone or not c or not rawget(c, "on") or c.context.dead
	end
	if gone then
		local keep = { heard = all.heard }
		for _, c in ipairs(all) do
			if rawget(c, "on") and not c.context.dead then
				table.insert(keep, c)
			end
		end
		hooks[s] = keep
	end
end
-- Only those of one side hear it, as with a RemoteEvent.
local function fire_side(s, side, ...)
	for _, c in ipairs(table.clone(hooks[s])) do
		if rawget(c, "on") and c.context.side == side and not c.context.dead then
			if rawget(c, "one") then
				rawset(c, "on", false)
			end
			start(c.f, c.context, ...)
		end
	end
end
local function heard(s)
	return s ~= nil and #hooks[s] > 0
end
W.signal, W.fire, W.heard = signal, fire, heard

-- Instances

local STATE = setmetatable({}, { __mode = "k" })
W.STATE = STATE
local classes = {}
-- What a class can do here. It goes to everything that is built on it.
local METHODS, EVENTS, GET, SET, MADE, AFTER = {}, {}, {}, {}, {}, {}
W.METHODS, W.EVENTS, W.GET, W.SET, W.MADE, W.AFTER = METHODS, EVENTS, GET, SET, MADE, AFTER
local function class(name)
	local c = classes[name]
	if c ~= nil then
		return c
	end
	local known = host.class(name)
	if not known then
		classes[name] = false
		return false
	end
	c = { name = name, make = known.make, props = known.props, fixed = known.fixed, is = {}, methods = {}, events = {}, get = {}, set = {}, after = {}, made = {}, defaults = nil }
	-- From the most general to this one, so that the nearest counts.
	for i = #known.bases, 1, -1 do
		local b = known.bases[i]
		c.is[b] = true
		for from, to in { [METHODS] = c.methods, [GET] = c.get, [SET] = c.set, [AFTER] = c.after } do
			for k, v in from[b] or {} do
				to[k] = v
			end
		end
		for _, e in EVENTS[b] or {} do
			c.events[e] = true
		end
		if MADE[b] then
			table.insert(c.made, MADE[b])
		end
	end
	classes[name] = c
	return c
end
local function usual(c, name)
	if not c.defaults then
		c.defaults = {}
		for k, v in host.defaults(c.name) do
			c.defaults[k] = T.from(v)
		end
	end
	return c.defaults[name]
end

local function is_instance(v)
	return STATE[v] ~= nil
end
W.is = is_instance
local function full(i)
	local s = STATE[i]
	local names = { s.name }
	local p = s.parent
	while p and p ~= GAME do
		table.insert(names, 1, STATE[p].name)
		p = STATE[p].parent
	end
	return table.concat(names, ".")
end
W.full = full
local function child(s, name)
	for _, k in s.kids do
		if STATE[k].name == name then
			return k
		end
	end
	return nil
end
W.child = function(i, name) return child(STATE[i], name) end
local function event(s, name)
	local e = s.signals[name]
	if not e then
		e = signal()
		s.signals[name] = e
	end
	return e
end
W.event = function(i, name) return event(STATE[i], name) end
W.tell = function(i, name, ...)
	local e = STATE[i].signals[name]
	if e then
		fire(e, ...)
	end
end
local function read(i, s, k)
	local c = s.class
	local get = c.get[k]
	if get then
		return get(i, s)
	end
	local v = s.props[k]
	if v ~= nil then
		return v
	end
	return usual(c, k)
end
W.get = function(i, k) return read(i, STATE[i], k) end

local function changed(i, s, k)
	local e = s.signals["~" .. k]
	if e then
		fire(e)
	end
	e = s.signals.Changed
	if e then
		if s.class.is.ValueBase then
			if k == "Value" then
				fire(e, s.props.Value)
			end
		else
			fire(e, k)
		end
	end
end
W.changed = function(i, k) changed(i, STATE[i], k) end

-- What kind of value a property takes, as a word for people.
local needs = { Vector3 = "Vector3", CFrame = "CFrame", Color3 = "Color3", Color3uint8 = "Color3", UDim = "UDim", UDim2 = "UDim2", Vector2 = "Vector2", BrickColor = "BrickColor", NumberRange = "NumberRange", NumberSequence = "NumberSequence", ColorSequence = "ColorSequence", Font = "Font", Rect = "Rect", PhysicalProperties = "PhysicalProperties", OptionalCFrame = "CFrame" }
local numbers = { Float32 = true, Float64 = true, Int32 = true, Int64 = true }
local function fit(s, k, kind, v)
	local t = typeof_(v)
	local function wrong(what)
		error(`Unable to assign property {k}. {what} expected, got {t}`, 4)
	end
	if numbers[kind] then
		local n = tonumber(v)
		if not n then
			wrong("number")
		end
		if kind == "Int32" or kind == "Int64" then
			n = if n >= 0 then math.floor(n + 0.5) else math.ceil(n - 0.5)
		end
		return n
	elseif kind == "Bool" then
		if t ~= "boolean" then
			wrong("boolean")
		end
	elseif kind == "String" or kind == "ContentId" or kind == "Content" or kind == "BinaryString" or kind == "SharedString" then
		if t ~= "string" and t ~= "number" then
			wrong("string")
		end
		return tostring(v)
	elseif kind == "Ref" then
		if v ~= nil and t ~= "Instance" then
			wrong("Object")
		end
	elseif string.sub(kind, 1, 5) == "Enum." then
		local name = string.sub(kind, 6)
		local item = T.item(name, v)
		if not item then
			error(`Unable to assign property {k}. EnumItem of type {name} expected, got {if t == "string" then `"{v}"` else t}`, 4)
		end
		return item
	elseif needs[kind] and t ~= needs[kind] then
		wrong(needs[kind])
	end
	return v
end
local function write(i, s, k, v)
	local c = s.class
	local kind = c.props[k]
	if kind then
		v = fit(s, k, kind, v)
	end
	local set = c.set[k]
	if set then
		set(i, s, v)
		return
	elseif not kind then
		if c.methods[k] or c.events[k] or c.get[k] then
			error(`Unable to assign property {k}. Property is read only`, 3)
		end
		error(`{k} is not a valid member of {c.name} "{full(i)}"`, 3)
	elseif c.fixed[k] then
		error(`Unable to assign property {k}. Property is read only`, 3)
	end
	local old = s.props[k]
	if old == nil then
		old = usual(c, k)
	end
	if old == v and (v ~= nil) then
		return
	end
	s.props[k] = v
	local after = c.after[k] or c.after["*"]
	if after then
		after(i, s, k, old)
	end
	changed(i, s, k)
end
W.set = function(i, k, v) write(i, STATE[i], k, v) end
-- Without a word to anybody.
W.put = function(i, k, v) STATE[i].props[k] = v end

local instance_meta
instance_meta = {
	__type = "Instance",
	__metatable = "The metatable is locked",
	__index = function(i, k)
		local s = STATE[i]
		local c = s.class
		if k == "Parent" then
			return s.parent
		elseif k == "Name" then
			return s.name
		elseif k == "ClassName" then
			return c.name
		end
		local m = c.methods[k]
		if m then
			return m
		end
		if c.get[k] or c.props[k] then
			return read(i, s, k)
		end
		if c.events[k] then
			return event(s, k)
		end
		local found = child(s, k)
		if found then
			return found
		end
		error(`{tostring(k)} is not a valid member of {c.name} "{full(i)}"`, 2)
	end,
	__newindex = function(i, k, v)
		local s = STATE[i]
		if k == "Parent" then
			W.move(i, v)
		elseif k == "Name" then
			s.name = tostring(v)
			changed(i, s, "Name")
		elseif k == "ClassName" then
			error("Unable to assign property ClassName. Property is read only", 2)
		else
			if now.side == "client" and s.class.is.ValueBase and W.inside(i, W.players) then
				once(`{now.script and STATE[now.script].name or "A script"}.client changes {full(i)}. On Roblox only this player's device would know, and the server keeps the old value. Ask the server with a RemoteEvent`)
			end
			write(i, s, k, v)
		end
	end,
	__tostring = function(i)
		return STATE[i].name
	end,
}
local function new(name)
	local c = class(name)
	local i = setmetatable({}, instance_meta)
	T.register(i, instance_meta)
	STATE[i] = { class = c, name = name, parent = nil, kids = {}, props = {}, attrs = {}, tags = {}, signals = {}, live = false }
	for _, m in c.made do
		m(i, STATE[i])
	end
	return i
end
W.new = function(name, parent, props)
	local i = new(name)
	for k, v in props or {} do
		if k == "Name" then
			STATE[i].name = v
		else
			write(i, STATE[i], k, v)
		end
	end
	if parent then
		W.move(i, parent)
	end
	return i
end

local function inside(i, where)
	local p = STATE[i].parent
	while p do
		if p == where then
			return true
		end
		p = STATE[p].parent
	end
	return false
end
W.inside = inside
local function each(i, f)
	for _, k in table.clone(STATE[i].kids) do
		f(k)
		each(k, f)
	end
end
W.each = each

-- Who wants to know about what comes into the game and what leaves it.
W.entered, W.left = {}, {}
local tagged, tag_signals = {}, {}
local function live(i, on)
	local s = STATE[i]
	if s.live == on then
		return
	end
	s.live = on
	for tag in s.tags do
		W.tag_changed(i, tag, on)
	end
	for _, f in if on then W.entered else W.left do
		f(i, s)
	end
end
function W.tag_changed(i, tag, on)
	local all = tagged[tag]
	if not all then
		all = {}
		tagged[tag] = all
	end
	local at = table.find(all, i)
	if on and not at then
		table.insert(all, i)
	elseif not on and at then
		table.remove(all, at)
	else
		return
	end
	local both = tag_signals[tag]
	if both then
		fire(if on then both[1] else both[2], i)
	end
end
function W.move(i, to)
	local s = STATE[i]
	if to ~= nil and not is_instance(to) then
		error(`Unable to assign property Parent. Object expected, got {typeof_(to)}`, 3)
	end
	if s.dead and to ~= nil then
		error(`The Parent property of {s.name} is locked, current parent: NULL, new parent {STATE[to].name}`, 3)
	end
	if s.service then
		error(`The Parent property of {s.name} is locked`, 3)
	end
	if s.parent == to then
		return
	end
	if to and (to == i or inside(to, i)) then
		error(`Attempt to set parent of {full(i)} to {full(to)} would result in circular reference`, 3)
	end
	local old = s.parent
	local family = { i }
	each(i, function(k) table.insert(family, k) end)
	if old then
		local p = old
		while p do
			local e = STATE[p].signals.DescendantRemoving
			if e then
				for _, k in family do
					fire(e, k)
				end
			end
			p = STATE[p].parent
		end
		local kids = STATE[old].kids
		table.remove(kids, table.find(kids, i))
	end
	s.parent = to
	if to then
		table.insert(STATE[to].kids, i)
	end
	local on = to ~= nil and (to == GAME or STATE[to].live)
	for _, k in family do
		live(k, on)
	end
	for _, k in family do
		local e = STATE[k].signals.AncestryChanged
		if e then
			fire(e, i, to)
		end
	end
	if old and STATE[old].signals.ChildRemoved then
		fire(STATE[old].signals.ChildRemoved, i)
	end
	if old and W.kids_changed then
		W.kids_changed(old)
	end
	if to and s.parent == to then
		if W.kids_changed then
			W.kids_changed(to)
		end
		local e = STATE[to].signals.ChildAdded
		if e then
			fire(e, i)
		end
		local p = to
		while p do
			e = STATE[p].signals.DescendantAdded
			if e then
				for _, k in family do
					fire(e, k)
				end
			end
			p = STATE[p].parent
		end
	end
	changed(i, s, "Parent")
end
local function destroy(i)
	local s = STATE[i]
	if s.dead then
		return
	end
	if s.signals.Destroying then
		fire(s.signals.Destroying)
	end
	W.move(i, nil)
	s.dead = true
	if s.context then
		s.context.dead = true
	end
	for _, k in table.clone(s.kids) do
		destroy(k)
	end
	for _, e in s.signals do
		hooks[e] = {}
	end
end
W.destroy = destroy

local function copy(i, map)
	local s = STATE[i]
	if read(i, s, "Archivable") == false then
		return nil
	end
	local n = new(s.class.name)
	local t = STATE[n]
	map[i] = n
	t.name = s.name
	t.props = table.clone(s.props)
	t.attrs = table.clone(s.attrs)
	t.tags = table.clone(s.tags)
	for _, k in s.kids do
		local c = copy(k, map)
		if c then
			STATE[c].parent = n
			table.insert(t.kids, c)
		end
	end
	return n
end
local function clone(i)
	local map = {}
	local n = copy(i, map)
	-- What pointed to something inside points to its copy now.
	for _, c in map do
		local p = STATE[c].props
		for k, v in p do
			if map[v] then
				p[k] = map[v]
			end
		end
	end
	return n
end
W.clone = clone

local function text_of(v, deep)
	local t = typeof_(v)
	if t == "string" then
		return if deep then `"{v}"` else v
	elseif t == "table" then
		if deep and deep > 3 then
			return "{...}"
		end
		local out = {}
		for k, x in v do
			if #out >= 40 then
				table.insert(out, "...")
				break
			end
			table.insert(out, if type(k) == "number" then text_of(x, (deep or 0) + 1) else `{text_of(k)} = {text_of(x, (deep or 0) + 1)}`)
		end
		return `\{{table.concat(out, ", ")}}`
	elseif t == "Instance" then
		return STATE[v].name
	end
	return tostring(v)
end
W.text_of = text_of

METHODS.Instance = {
	FindFirstChild = function(i, name, deep)
		local s = STATE[i]
		name = tostring(name)
		local c = child(s, name)
		if c or not deep then
			return c
		end
		for _, k in s.kids do
			local f = k:FindFirstChild(name, true)
			if f then
				return f
			end
		end
		return nil
	end,
	WaitForChild = function(i, name, limit)
		local s = STATE[i]
		local from = clock
		local warned = false
		while true do
			local c = child(s, name)
			if c then
				return c
			end
			if limit and clock - from >= limit then
				return nil
			end
			if not limit and not warned and clock - from > 5 then
				warned = true
				host.log(`warning: Infinite yield possible on '{full(i)}:WaitForChild("{name}")'`, false)
			end
			pause(0)
		end
	end,
	FindFirstChildOfClass = function(i, name)
		for _, k in STATE[i].kids do
			if STATE[k].class.name == name then
				return k
			end
		end
		return nil
	end,
	FindFirstChildWhichIsA = function(i, name, deep)
		for _, k in STATE[i].kids do
			if STATE[k].class.is[name] then
				return k
			end
			local f = deep and k:FindFirstChildWhichIsA(name, true)
			if f then
				return f
			end
		end
		return nil
	end,
	FindFirstAncestor = function(i, name)
		local p = STATE[i].parent
		while p and STATE[p].name ~= name do
			p = STATE[p].parent
		end
		return p
	end,
	FindFirstAncestorOfClass = function(i, name)
		local p = STATE[i].parent
		while p and STATE[p].class.name ~= name do
			p = STATE[p].parent
		end
		return p
	end,
	FindFirstAncestorWhichIsA = function(i, name)
		local p = STATE[i].parent
		while p and not STATE[p].class.is[name] do
			p = STATE[p].parent
		end
		return p
	end,
	FindFirstDescendant = function(i, name) return i:FindFirstChild(name, true) end,
	GetChildren = function(i) return table.clone(STATE[i].kids) end,
	GetDescendants = function(i)
		local all = {}
		each(i, function(k) table.insert(all, k) end)
		return all
	end,
	IsA = function(i, name) return STATE[i].class.is[name] == true end,
	IsDescendantOf = function(i, other) return other == nil and STATE[i].parent == nil or other ~= nil and inside(i, other) end,
	IsAncestorOf = function(i, other) return inside(other, i) end,
	GetFullName = function(i) return full(i) end,
	Destroy = destroy,
	Remove = function(i) W.move(i, nil) end,
	ClearAllChildren = function(i)
		for _, k in table.clone(STATE[i].kids) do
			destroy(k)
		end
	end,
	Clone = clone,
	GetAttribute = function(i, k) return STATE[i].attrs[k] end,
	GetAttributes = function(i) return table.clone(STATE[i].attrs) end,
	SetAttribute = function(i, k, v)
		local t = typeof_(v)
		if t == "table" or t == "function" or t == "Instance" then
			error(`{if t == "Instance" then "Instance" else t} is not a supported attribute type`, 2)
		end
		local s = STATE[i]
		if s.attrs[k] == v then
			return
		end
		s.attrs[k] = v
		local e = s.signals["@" .. k]
		if e then
			fire(e)
		end
		e = s.signals.AttributeChanged
		if e then
			fire(e, k)
		end
	end,
	GetAttributeChangedSignal = function(i, k) return event(STATE[i], "@" .. k) end,
	GetPropertyChangedSignal = function(i, k)
		local s = STATE[i]
		if not s.class.props[k] and not s.class.get[k] and k ~= "Parent" and k ~= "Name" then
			error(`{tostring(k)} is not a valid property name.`, 2)
		end
		return event(s, "~" .. k)
	end,
	HasTag = function(i, t) return STATE[i].tags[t] == true end,
	AddTag = function(i, t)
		local s = STATE[i]
		if not s.tags[t] then
			s.tags[t] = true
			if s.live then
				W.tag_changed(i, t, true)
			end
		end
	end,
	RemoveTag = function(i, t)
		local s = STATE[i]
		if s.tags[t] then
			s.tags[t] = nil
			if s.live then
				W.tag_changed(i, t, false)
			end
		end
	end,
	GetTags = function(i)
		local all = {}
		for t in STATE[i].tags do
			table.insert(all, t)
		end
		return all
	end,
	GetActor = function() return nil end,
	GetDebugId = function(i) return `0_{string.format("%p", i)}` end,
}
METHODS.Instance.children = METHODS.Instance.GetChildren
METHODS.Instance.Children = METHODS.Instance.GetChildren
METHODS.Instance.destroy = destroy
METHODS.Instance.clone = clone
METHODS.Instance.isA = METHODS.Instance.IsA
METHODS.Instance.findFirstChild = METHODS.Instance.FindFirstChild
EVENTS.Instance = { "ChildAdded", "ChildRemoved", "DescendantAdded", "DescendantRemoving", "AncestryChanged", "Changed", "AttributeChanged", "Destroying" }

-- The game and its services

local hidden = { ServerScriptService = true, ServerStorage = true }
METHODS.ServiceProvider = {
	GetService = function(_, name)
		local s = child(STATE[GAME], name)
		if s and STATE[s].class.name == name then
			return s
		end
		for _, k in STATE[GAME].kids do
			if STATE[k].class.name == name then
				return k
			end
		end
		local c = class(name)
		if not c then
			error(`'{tostring(name)}' is not a valid Service name`, 2)
		end
		if c.make and not METHODS[name] then
			error(`'{tostring(name)}' is not a valid Service name`, 2)
		end
		local i = new(name)
		STATE[i].parent, STATE[i].service, STATE[i].live = GAME, true, true
		table.insert(STATE[GAME].kids, i)
		return i
	end,
	FindService = function(_, name) return child(STATE[GAME], name) end,
}
METHODS.ServiceProvider.getService = METHODS.ServiceProvider.GetService
local closing = {}
METHODS.DataModel = {
	BindToClose = function(_, f) table.insert(closing, { f = f, context = now }) end,
	IsLoaded = function() return true end,
	GetObjects = function() error("GetObjects can't be used by game scripts", 2) end,
}
EVENTS.DataModel = { "Loaded", "Close" }
GET.DataModel = {
	Workspace = function() return SPACE end,
	workspace = function() return SPACE end,
	PlaceId = function() return 0 end,
	GameId = function() return 0 end,
	JobId = function() return "" end,
	PlaceVersion = function() return 1 end,
	CreatorId = function() return 0 end,
	PrivateServerId = function() return "" end,
	PrivateServerOwnerId = function() return 0 end,
	CreatorType = function() return T.Enum.CreatorType.User end,
}

METHODS.CollectionService = {
	GetTagged = function(_, t) return table.clone(tagged[t] or {}) end,
	HasTag = function(_, i, t) return i:HasTag(t) end,
	AddTag = function(_, i, t) i:AddTag(t) end,
	RemoveTag = function(_, i, t) i:RemoveTag(t) end,
	GetTags = function(_, i) return i:GetTags() end,
	GetAllTags = function()
		local all = {}
		for t, l in tagged do
			if #l > 0 then
				table.insert(all, t)
			end
		end
		return all
	end,
	GetInstanceAddedSignal = function(_, t)
		tag_signals[t] = tag_signals[t] or { signal(), signal() }
		return tag_signals[t][1]
	end,
	GetInstanceRemovedSignal = function(_, t)
		tag_signals[t] = tag_signals[t] or { signal(), signal() }
		return tag_signals[t][2]
	end,
}

local bound = {}
METHODS.RunService = {
	IsServer = function() return now.side == "server" end,
	IsClient = function() return now.side == "client" end,
	IsStudio = function() return true end,
	IsRunning = function() return true end,
	IsRunMode = function() return false end,
	IsEdit = function() return false end,
	BindToRenderStep = function(_, name, order, f)
		if now.side == "server" then
			error("RunService:BindToRenderStep can only be called from a local script.", 2)
		end
		bound[name] = { name = name, order = if type(order) == "number" then order else order.Value, f = f, context = now }
	end,
	UnbindFromRenderStep = function(_, name) bound[name] = nil end,
}
EVENTS.RunService = { "Heartbeat", "Stepped", "RenderStepped", "PreRender", "PreAnimation", "PreSimulation", "PostSimulation" }
GET.RunService = {}
for _, e in { "RenderStepped", "PreRender" } do
	GET.RunService[e] = function(_, s)
		if now.side == "server" then
			error(`{e} event can only be used from local scripts`, 3)
		end
		return event(s, e)
	end
end

-- Values that go from one side to the other lose what can't travel.
local function travel(v, way, seen)
	local t = typeof_(v)
	if t == "function" or t == "thread" then
		return nil
	elseif t == "Instance" then
		for name in hidden do
			local s = child(STATE[GAME], name)
			if way == "client" and s and inside(v, s) then
				once(`{full(v)} was sent to a player, who gets nil: {name} exists on the server only`)
				return nil
			end
		end
		return v
	elseif t ~= "table" then
		return v
	end
	seen = seen or {}
	if seen[v] then
		error("tables cannot be cyclic", 3)
	end
	seen[v] = true
	local out = {}
	for k, x in next, v do
		out[if type(k) == "number" then k else tostring(k)] = travel(x, way, seen)
	end
	seen[v] = nil
	return out
end
local function pack_up(way, ...)
	local n = select("#", ...)
	local all = { ... }
	for i = 1, n do
		all[i] = travel(all[i], way)
	end
	return n, all
end
local function need(side, what)
	if now.side ~= side then
		error(`{what} can only be called from the {side}`, 3)
	end
end
local function to_client(i, ...)
	local n, all = pack_up("client", ...)
	fire_side(event(STATE[i], "OnClientEvent"), "client", table.unpack(all, 1, n))
end
local remote = {
	FireServer = function(i, ...)
		need("client", "FireServer")
		local n, all = pack_up("server", ...)
		fire_side(event(STATE[i], "OnServerEvent"), "server", W.player, table.unpack(all, 1, n))
	end,
	FireClient = function(i, player, ...)
		need("server", "FireClient")
		if not is_instance(player) or not STATE[player].class.is.Player then
			error("FireClient: player argument must be a Player object", 2)
		end
		to_client(i, ...)
	end,
	FireAllClients = function(i, ...)
		need("server", "FireAllClients")
		to_client(i, ...)
	end,
}
METHODS.RemoteEvent, METHODS.UnreliableRemoteEvent = remote, remote
METHODS.BaseRemoteEvent = remote
EVENTS.BaseRemoteEvent = { "OnServerEvent", "OnClientEvent" }
EVENTS.RemoteEvent, EVENTS.UnreliableRemoteEvent = EVENTS.BaseRemoteEvent, EVENTS.BaseRemoteEvent
-- A question waits for its answer, which may take its time.
local function ask(f, context, ...)
	local thread, from = coroutine.running(), now
	local done, out, n, err = false, nil, 0, nil
	local waits = false
	local args, count = { ... }, select("#", ...)
	start(function()
		local got = table.pack(pcall(f, table.unpack(args, 1, count)))
		done = true
		if got[1] then
			out, n = { table.unpack(got, 2, got.n) }, got.n - 1
		else
			err = got[2]
		end
		if waits then
			resume(thread, from)
		end
	end, context)
	if not done then
		waits = true
		coroutine.yield()
	end
	if err then
		error(err, 0)
	end
	return table.unpack(out, 1, n)
end
local function answered(name)
	return function(_, s, f)
		if f ~= nil and type(f) ~= "function" then
			error(`{name} is a callback member of {s.class.name}; you can only set the callback value`, 4)
		end
		s[name], s[name .. "!"] = f, now
	end
end
METHODS.RemoteFunction = {
	InvokeServer = function(i, ...)
		need("client", "InvokeServer")
		local s = STATE[i]
		while not s.OnServerInvoke do
			pause(0)
		end
		local n, all = pack_up("server", ...)
		local m, out = pack_up("client", ask(s.OnServerInvoke, s["OnServerInvoke!"], W.player, table.unpack(all, 1, n)))
		return table.unpack(out, 1, m)
	end,
	InvokeClient = function(i, _, ...)
		need("server", "InvokeClient")
		local s = STATE[i]
		while not s.OnClientInvoke do
			pause(0)
		end
		local n, all = pack_up("client", ...)
		return ask(s.OnClientInvoke, s["OnClientInvoke!"], table.unpack(all, 1, n))
	end,
}
SET.RemoteFunction = { OnServerInvoke = answered("OnServerInvoke"), OnClientInvoke = answered("OnClientInvoke") }
METHODS.BindableEvent = { Fire = function(i, ...) fire(event(STATE[i], "Event"), ...) end }
EVENTS.BindableEvent = { "Event" }
METHODS.BindableFunction = { Invoke = function(i, ...)
	local s = STATE[i]
	while not s.OnInvoke do
		pause(0)
	end
	return ask(s.OnInvoke, s["OnInvoke!"], ...)
end }
SET.BindableFunction = { OnInvoke = answered("OnInvoke") }

-- Tweens

local curves = {
	Linear = function(t) return t end,
	Sine = function(t) return 1 - math.cos(t * math.pi / 2) end,
	Quad = function(t) return t ^ 2 end,
	Cubic = function(t) return t ^ 3 end,
	Quart = function(t) return t ^ 4 end,
	Quint = function(t) return t ^ 5 end,
	Exponential = function(t) return if t <= 0 then 0 else 2 ^ (10 * (t - 1)) end,
	Circular = function(t) return 1 - math.sqrt(1 - t ^ 2) end,
	Back = function(t) return t ^ 2 * (2.70158 * t - 1.70158) end,
	Elastic = function(t) return if t <= 0 then 0 elseif t >= 1 then 1 else -(2 ^ (10 * (t - 1))) * math.sin((t - 1.075) * (2 * math.pi) / 0.3) end,
	Bounce = function(t)
		t = 1 - t
		local n, d = 7.5625, 2.75
		local v = if t < 1 / d then n * t ^ 2 elseif t < 2 / d then n * (t - 1.5 / d) ^ 2 + 0.75 elseif t < 2.5 / d then n * (t - 2.25 / d) ^ 2 + 0.9375 else n * (t - 2.625 / d) ^ 2 + 0.984375
		return 1 - v
	end,
}
local function ease(t, style, dir)
	local f = curves[style.Name] or curves.Linear
	t = math.clamp(t, 0, 1)
	if dir.Name == "In" then
		return f(t)
	elseif dir.Name == "Out" then
		return 1 - f(1 - t)
	end
	return if t < 0.5 then f(t * 2) / 2 else 1 - f(2 - t * 2) / 2
end
local function between(a, b, t)
	local k = typeof_(a)
	if k == "number" or k == "Vector3" then
		return a + (b - a) * t
	elseif k == "boolean" or k == "EnumItem" or k == "string" then
		return if t >= 1 then b else a
	elseif k == "UDim" then
		return T.UDim.new(a.Scale + (b.Scale - a.Scale) * t, a.Offset + (b.Offset - a.Offset) * t)
	end
	return a:Lerp(b, t)
end
local tweens = {}
METHODS.TweenService = {
	Create = function(_, what, info, goals)
		if not is_instance(what) then
			error("Argument 1 missing or nil", 2)
		elseif typeof_(info) ~= "TweenInfo" then
			error(`Unable to cast {typeof_(info)} to TweenInfo`, 2)
		end
		local s = STATE[what]
		for k, v in goals do
			local have = (s.class.props[k] or s.class.get[k]) and read(what, s, k)
			if have == nil then
				error(`TweenService:Create no property named '{k}' for object '{s.name}'`, 2)
			elseif typeof_(have) ~= typeof_(v) then
				error(`TweenService:Create property named '{k}' cannot be tweened due to type mismatch (property is a '{typeof_(have)}', but given type is '{typeof_(v)}')`, 2)
			end
		end
		local t = new("Tween")
		local o = STATE[t]
		o.what, o.info, o.goals = what, info, goals
		o.props.PlaybackState = T.Enum.PlaybackState.Begin
		return t
	end,
	GetValue = function(_, t, style, dir) return ease(t, style, dir) end,
	SmoothDamp = function(_, a, b) return b, a end,
}
GET.Tween = { Instance = function(_, s) return s.what end, TweenInfo = function(_, s) return s.info end, PlaybackState = function(_, s) return s.props.PlaybackState end }
GET.TweenBase = { PlaybackState = GET.Tween.PlaybackState }
METHODS.TweenBase = {
	Play = function(t)
		local s = STATE[t]
		if s.props.PlaybackState.Name ~= "Paused" then
			s.from, s.at = nil, 0
		end
		s.props.PlaybackState = T.Enum.PlaybackState.Playing
		-- The newest one has the property for itself.
		for other in tweens do
			local o = STATE[other]
			if other ~= t and o.what == s.what then
				for k in s.goals do
					if o.goals[k] ~= nil then
						tweens[other] = nil
						o.props.PlaybackState = T.Enum.PlaybackState.Cancelled
						fire(event(o, "Completed"), o.props.PlaybackState)
						break
					end
				end
			end
		end
		tweens[t] = true
	end,
	Pause = function(t)
		tweens[t] = nil
		STATE[t].props.PlaybackState = T.Enum.PlaybackState.Paused
	end,
	Cancel = function(t)
		local s = STATE[t]
		local on = tweens[t]
		tweens[t] = nil
		s.from, s.at = nil, 0
		s.props.PlaybackState = T.Enum.PlaybackState.Cancelled
		if on then
			fire(event(s, "Completed"), s.props.PlaybackState)
		end
	end,
}
EVENTS.TweenBase = { "Completed" }
local function run_tweens(dt)
	for t in table.clone(tweens) do
		local s = STATE[t]
		local i = s.info
		s.at += dt
		if STATE[s.what].dead then
			tweens[t] = nil
			continue
		end
		local at = s.at - i.DelayTime
		if at < 0 then
			continue
		end
		if not s.from then
			s.from = {}
			for k in s.goals do
				s.from[k] = read(s.what, STATE[s.what], k)
			end
		end
		local whole = math.max(i.Time, 1e-6)
		local one = if i.Reverses then whole * 2 else whole
		local rounds = at / one
		local over = i.RepeatCount >= 0 and rounds >= i.RepeatCount + 1
		local p = if over then (if i.Reverses then 0 else 1) else (rounds % 1) * (one / whole)
		if p > 1 then
			p = 2 - p
		end
		p = if p >= 1 then 1 elseif p <= 0 then 0 else ease(p, i.EasingStyle, i.EasingDirection)
		for k, goal in s.goals do
			write(s.what, STATE[s.what], k, if p == 1 then goal else between(s.from[k], goal, p))
		end
		if over then
			tweens[t] = nil
			s.props.PlaybackState = T.Enum.PlaybackState.Completed
			fire(event(s, "Completed"), s.props.PlaybackState)
		end
	end
end

-- What is kept between games. It lasts as long as this engine is open.

local store = host.json_decode(host.kept()) or {}
local function savable(v, seen)
	local t = typeof_(v)
	if t == "table" then
		if seen[v] then
			error("cyclic tables can't be stored", 3)
		end
		seen[v] = true
		local lists, names = 0, 0
		for k, x in v do
			if type(k) == "number" then lists += 1 else names += 1 end
			savable(x, seen)
		end
		if lists > 0 and names > 0 then
			error("Cannot store a table that has both numbers and words as keys in a data store", 3)
		end
		seen[v] = nil
	elseif t ~= "string" and t ~= "number" and t ~= "boolean" and t ~= "nil" then
		error(`104: Cannot store {t} in data store. Data stores can only accept valid UTF-8 characters.`, 3)
	end
end
local function plainly(v)
	if v == nil then
		return nil
	end
	return host.json_decode(host.json_encode({ v }))[1]
end
METHODS.DataStoreService = {
	GetDataStore = function(_, name, scope)
		if now.side ~= "server" then
			error("DataStore can't be accessed from client", 2)
		end
		local i = new("DataStore")
		STATE[i].name, STATE[i].box = "DataStore", `{name}/{scope or "global"}`
		return i
	end,
	GetOrderedDataStore = function(_, name, scope)
		local i = new("OrderedDataStore")
		STATE[i].box = `ordered/{name}/{scope or "global"}`
		return i
	end,
	GetGlobalDataStore = function(g) return g:GetDataStore("global") end,
	GetRequestBudgetForRequestType = function() return 100 end,
}
local function box(i)
	local n = STATE[i].box
	store[n] = store[n] or {}
	return store[n]
end
local function key(k)
	k = tostring(k)
	if #k == 0 or #k > 50 then
		error("105: Key name must be from 1 to 50 characters.", 3)
	end
	return k
end
local function keep(i, k, v)
	savable(v, {})
	box(i)[key(k)] = plainly(v)
	host.keep(host.json_encode(store))
end
METHODS.GlobalDataStore = {
	GetAsync = function(i, k) return plainly(box(i)[key(k)]) end,
	SetAsync = function(i, k, v) keep(i, k, v) return "1" end,
	UpdateAsync = function(i, k, f)
		local v = f(plainly(box(i)[key(k)]))
		if v ~= nil then
			keep(i, k, v)
		end
		return plainly(box(i)[key(k)])
	end,
	IncrementAsync = function(i, k, by)
		local v = (box(i)[key(k)] or 0) + (by or 1)
		keep(i, k, v)
		return v
	end,
	RemoveAsync = function(i, k)
		local v = box(i)[key(k)]
		keep(i, k, nil)
		return v
	end,
}
METHODS.OrderedDataStore = {
	GetSortedAsync = function(i, up, size, low, high)
		local all = {}
		for k, v in box(i) do
			if (not low or v >= low) and (not high or v <= high) then
				table.insert(all, { key = k, value = v })
			end
		end
		table.sort(all, function(a, b) return if up then a.value < b.value else a.value > b.value end)
		local at = 0
		local pages = { IsFinished = false }
		function pages.GetCurrentPage()
			return table.move(all, at + 1, math.min(at + size, #all), 1, {})
		end
		function pages.AdvanceToNextPageAsync()
			at += size
			pages.IsFinished = at + size >= #all
		end
		pages.IsFinished = size >= #all
		return pages
	end,
}

METHODS.HttpService = {
	JSONEncode = function(_, v) return host.json_encode(v) end,
	JSONDecode = function(_, t)
		local ok, v = host.json_decode(t)
		if ok == nil and v then
			error("Can't parse JSON", 2)
		end
		return ok
	end,
	GenerateGUID = function(_, wrap)
		local id = string.gsub("xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx", "[xy]", function(c)
			return string.format("%X", if c == "x" then math.random(0, 15) else math.random(8, 11))
		end)
		return if wrap == false then id else `\{{id}}`
	end,
	UrlEncode = function(_, t)
		return (string.gsub(t, "[^%w%-_%.~]", function(c) return string.format("%%%02X", string.byte(c)) end))
	end,
	GetAsync = function() error("Http requests are not made while trying a game out in Railshot", 2) end,
	PostAsync = function() error("Http requests are not made while trying a game out in Railshot", 2) end,
	RequestAsync = function() error("Http requests are not made while trying a game out in Railshot", 2) end,
}
METHODS.Debris = { AddItem = function(_, i, t)
	later(coroutine.create(function() destroy(i) end), t or 10, SERVER)
end }
-- Shops, badges and other places need the real Roblox. Here nobody owns anything, and buying only tells of it.
METHODS.MarketplaceService = {
	UserOwnsGamePassAsync = function() return false end,
	PlayerOwnsAsset = function() return false end,
	PromptGamePassPurchase = function(i, p, id)
		log(`a player would be asked to buy the game pass {id}. Nothing is bought in Railshot`)
		later(coroutine.create(function() fire(event(STATE[i], "PromptGamePassPurchaseFinished"), p, id, false) end), 0.5, SERVER)
	end,
	PromptProductPurchase = function(i, p, id)
		log(`a player would be asked to buy the product {id}. Nothing is bought in Railshot`)
		later(coroutine.create(function() fire(event(STATE[i], "PromptProductPurchaseFinished"), p.UserId, id, false) end), 0.5, SERVER)
	end,
	PromptPurchase = function(_, _, id) log(`a player would be asked to buy {id}. Nothing is bought in Railshot`) end,
	GetProductInfo = function(_, id) return { Name = `Product {id}`, PriceInRobux = 0, Description = "" } end,
	GetProductInfoAsync = function(_, id) return { Name = `Product {id}`, PriceInRobux = 0, Description = "" } end,
}
EVENTS.MarketplaceService = { "PromptGamePassPurchaseFinished", "PromptProductPurchaseFinished", "PromptPurchaseFinished" }
SET.MarketplaceService = { ProcessReceipt = answered("ProcessReceipt") }
METHODS.BadgeService = {
	AwardBadge = function(_, _, id) log(`the badge {id} was awarded`) return true end,
	AwardBadgeAsync = function(_, _, id) log(`the badge {id} was awarded`) return true end,
	UserHasBadgeAsync = function() return false end,
	GetBadgeInfoAsync = function(_, id) return { Name = `Badge {id}`, IsEnabled = true } end,
}
local function no_teleport()
	log("a player would be taken to another place. That only works on Roblox")
end
METHODS.TeleportService = { Teleport = no_teleport, TeleportAsync = no_teleport, TeleportToPlaceInstance = no_teleport, ReserveServer = function() return "code" end, GetLocalPlayerTeleportData = function() return nil end }
METHODS.MessagingService = {
	PublishAsync = function(i, topic, message) fire(event(STATE[i], "#" .. topic), { Data = plainly(message), Sent = os.time() }) end,
	SubscribeAsync = function(i, topic, f) return connect(event(STATE[i], "#" .. topic), f) end,
}
METHODS.PolicyService = { GetPolicyInfoForPlayerAsync = function() return { ArePaidRandomItemsRestricted = false, AllowedExternalLinkReferences = {} } end }
METHODS.LocalizationService = { GetTranslatorForPlayerAsync = function() return { Translate = function(_, _, t) return t end } end, GetCountryRegionForPlayerAsync = function() return "US" end }
METHODS.TextService = { GetTextSize = function(_, t, size) return T.Vector2.new(host.text_width(t, size), size) end, FilterStringAsync = function(_, t)
	return { GetNonChatStringForBroadcastAsync = function() return t end, GetNonChatStringForUserAsync = function() return t end, GetChatForUserAsync = function() return t end }
end }
METHODS.ContentProvider = { PreloadAsync = function() end, Preload = function() end }
METHODS.PhysicsService = {}
for _, n in { "RegisterCollisionGroup", "CollisionGroupSetCollidable", "UnregisterCollisionGroup" } do
	METHODS.PhysicsService[n] = function() once("collision groups are kept in the place, but everything collides here") end
end
METHODS.AnalyticsService = setmetatable({}, { __index = function() return function() end end })
METHODS.TextChatService = { }
METHODS.Chat = { Chat = function(_, _, t) log(`{text_of(t)}`) end, FilterStringForBroadcast = function(_, t) return t end }
METHODS.InsertService = { LoadAsset = function(_, id) error(`the asset {id} can only be loaded on Roblox`, 2) end }
METHODS.GroupService = { GetGroupInfoAsync = function() return {} end, GetGroupsAsync = function() return {} end }
-- Sounds are on Roblox's servers, so here they only keep the time.
METHODS.Sound = {
	Play = function(i)
		W.set(i, "Playing", true)
		W.tell(i, "Played", W.get(i, "SoundId"))
	end,
	Stop = function(i)
		W.set(i, "Playing", false)
		W.tell(i, "Stopped", W.get(i, "SoundId"))
	end,
	Pause = function(i) W.set(i, "Playing", false) end,
	Resume = function(i) W.set(i, "Playing", true) end,
}
METHODS.SoundService = { PlayLocalSound = function() end, SetListener = function() end }

-- What scripts see

local function legacy(old, new_)
	return function(...)
		once(`{old} is out of date, use {new_}`)
		return ...
	end
end
local globals
local modules = {}
local function environment(script)
	return setmetatable({ script = script }, { __index = globals })
end
local function load_script(i)
	local s = STATE[i]
	local f, err = host.load(s.props.Source or "", s.file or s.name, environment(i))
	if not f then
		host.log(err, true)
	end
	return f
end
local function require_(m)
	if typeof_(m) ~= "Instance" or not STATE[m].class.is.ModuleScript then
		error(if type(m) == "number" then "modules by their id can only be loaded on Roblox" else "Attempted to call require with invalid argument(s).", 2)
	end
	local all = STATE[m]
	all.loaded = all.loaded or {}
	local have = all.loaded[now.side]
	if have then
		if have.busy then
			error(`Requested module was required recursively: {full(m)}`, 2)
		end
		return have.value
	end
	have = { busy = true }
	all.loaded[now.side] = have
	local f = load_script(m)
	if not f then
		all.loaded[now.side] = nil
		error("Requested module experienced an error while loading", 2)
	end
	local got = table.pack(f())
	if got.n ~= 1 then
		all.loaded[now.side] = nil
		error("Module code did not return exactly one value", 2)
	end
	have.busy, have.value = false, got[1]
	return got[1]
end

local function words(...)
	local out = {}
	for i = 1, select("#", ...) do
		out[i] = text_of((select(i, ...)))
	end
	return table.concat(out, " ")
end
-- Time of the game and not of the computer, so that a game goes the same way every time it is tried out.
local born = os.time()
globals = {
	print = function(...) log(words(...)) end,
	warn = function(...) log("warning: " .. words(...)) end,
	error = error, assert = assert, pcall = pcall, xpcall = xpcall, select = select, next = next, pairs = pairs, ipairs = ipairs, tonumber = tonumber, tostring = tostring, unpack = unpack,
	rawget = rawget, rawset = rawset, rawequal = rawequal, rawlen = rawlen, setmetatable = setmetatable, getmetatable = getmetatable, newproxy = newproxy, gcinfo = gcinfo,
	type = function(v)
		local t = typeof_(v)
		return if t == "Vector3" then "vector" elseif type(v) == "table" and t ~= "table" then "userdata" else type(v)
	end,
	typeof = typeof_,
	math = math, string = string, table = table, bit32 = bit32, buffer = buffer, utf8 = utf8, coroutine = coroutine, vector = vector,
	os = table.freeze({ time = os.time, date = os.date, clock = function() return clock end, difftime = os.difftime }),
	debug = table.freeze({ traceback = debug.traceback, info = debug.info, profilebegin = function() end, profileend = function() end, setmemorycategory = function() end, resetmemorycategory = function() end }),
	task = task, require = require_, _G = {}, shared = {}, _VERSION = "Luau",
	wait = function(t) once("wait() is out of date, use task.wait()") return pause(math.max(0.03, t or 0)), clock end,
	spawn = function(f) once("spawn() is out of date, use task.spawn()") return task.defer(f) end,
	delay = function(t, f) once("delay() is out of date, use task.delay()") return task.delay(t, f) end,
	tick = function() return born + clock end,
	time = function() return clock end,
	elapsedTime = function() return clock end,
	version = function() return "0.751" end,
	loadstring = function() error("loadstring() is not available", 2) end,
	settings = function() error("The current thread cannot access 'settings'", 2) end,
	UserSettings = function() return new("UserSettings") end,
	Instance = table.freeze({ new = function(name, parent)
		local c = type(name) == "string" and class(name)
		if not c or not c.make then
			error(`Unable to create an Instance of type "{tostring(name)}"`, 2)
		end
		local i = new(name)
		if parent ~= nil then
			W.move(i, parent)
		end
		return i
	end, fromExisting = clone }),
}
for _, k in { "Vector3", "Vector3int16", "CFrame", "Vector2", "UDim", "UDim2", "Rect", "Color3", "BrickColor", "NumberRange", "NumberSequence", "NumberSequenceKeypoint", "ColorSequence", "ColorSequenceKeypoint", "Ray", "Region3", "PhysicalProperties", "Font", "Axes", "Faces", "Enum", "TweenInfo", "RaycastParams", "OverlapParams", "Random", "DateTime", "PathWaypoint" } do
	globals[k] = T[k]
end
W.globals = globals

-- Where scripts run by themselves
local function side_of(i, s)
	if s.class.is.ModuleScript or read(i, s, "Enabled") == false or read(i, s, "Disabled") == true then
		return nil
	end
	local function within(name)
		local p = child(STATE[GAME], name)
		return p and inside(i, p)
	end
	local context = read(i, s, "RunContext")
	context = context and context.Name or "Legacy"
	if s.class.is.LocalScript or context == "Client" then
		if W.player and (inside(i, W.player) or W.character and inside(i, W.character)) or context == "Client" and (within("ReplicatedStorage") or within("ReplicatedFirst") or within("Workspace")) then
			return "client"
		end
		return nil
	end
	if within("ServerScriptService") or within("Workspace") or W.player and inside(i, W.player) and context == "Legacy" then
		return "server"
	end
	return nil
end
local ready = {}
local function launch(i, s)
	local side = side_of(i, s)
	if not side or s.context and not s.context.dead then
		return
	end
	s.context = { side = side, script = i }
	s.file = `{s.name}.{side}`
	local f = load_script(i)
	if f then
		start(f, s.context)
	end
end
W.entered[#W.entered + 1] = function(i, s)
	if s.class.is.LuaSourceContainer and not s.class.is.ModuleScript then
		table.insert(ready, i)
	end
end
W.left[#W.left + 1] = function(_, s)
	if s.context then
		s.context.dead = true
	end
end
local function switched(i, s)
	if side_of(i, s) then
		table.insert(ready, i)
	elseif s.context then
		s.context.dead = true
	end
end
AFTER.BaseScript = { Enabled = switched, Disabled = switched }
function W.launch()
	while #ready > 0 do
		local all = ready
		ready = {}
		for _, i in all do
			if STATE[i].live then
				launch(i, STATE[i])
			end
		end
	end
end

-- The place as it was written

function W.build()
	local all = host.tree()
	local made = {}
	for n, o in all do
		local c = class(o.class)
		if not c then
			once(`{o.class} isn't known here`)
			c = class("Folder")
		end
		local i = new(c.name)
		local s = STATE[i]
		s.name = o.name
		for k, v in o.props do
			if c.props[k] then
				s.props[k] = T.from(v)
			end
		end
		for k, v in o.attrs do
			s.attrs[k] = T.from(v)
		end
		for _, t in o.tags do
			s.tags[t] = true
		end
		made[n] = i
		if n == 1 then
			GAME = i
			W.game, s.live = i, true
		else
			local p = made[o.parent]
			s.parent = p
			table.insert(STATE[p].kids, i)
			if o.parent == 1 then
				s.service = true
				if o.class == "Workspace" then
					SPACE = i
				end
			end
		end
	end
	-- What points to others can be put in once all are there.
	for n, o in all do
		for k, to in o.refs do
			STATE[made[n]].props[k] = made[to]
		end
	end
	W.space = SPACE
	globals.game, globals.Game, globals.workspace, globals.Workspace = GAME, GAME, SPACE, SPACE
	W.players = GAME:GetService("Players")
	W.prepare()
	each(GAME, function(i) live(i, true) end)
end

-- One step of the game, 60 times a second

W.early, W.late = {}, {}
function W.step(dt)
	clock += dt
	for _, f in W.early do
		f(dt)
	end
	W.launch()
	wake()
	local run = STATE[GAME:GetService("RunService")]
	local function tell(name, ...)
		local e = run.signals[name]
		if e then
			fire(e, ...)
		end
	end
	run_tweens(dt)
	tell("PreAnimation", dt)
	tell("PreSimulation", dt)
	tell("Stepped", clock, dt)
	tell("PostSimulation", dt)
	tell("Heartbeat", dt)
	if next(bound) then
		local all = {}
		for _, b in bound do
			table.insert(all, b)
		end
		table.sort(all, function(a, b) return a.order < b.order end)
		for _, b in all do
			start(b.f, b.context, dt)
		end
	end
	tell("PreRender", dt)
	tell("RenderStepped", dt)
	W.launch()
	for _, f in W.late do
		f(dt)
	end
end

-- The game ends: everybody leaves, and what waits for the end gets its turn.
function W.finish()
	if W.player then
		fire(event(STATE[W.players], "PlayerRemoving"), W.player)
	end
	for _, c in closing do
		start(c.f, c.context)
	end
end

-- Run a piece of code as the server, or as the player with `-- client` in its first line.
function W.run(code)
	local context = { side = if string.find(code, "^%s*%-%-%s*client") then "client" else "server" }
	local env = environment(nil)
	local f = host.load("return " .. code, "code", env)
	local err
	if not f then
		f, err = host.load(code, "code", env)
	end
	if not f then
		error(err, 0)
	end
	local out
	local thread = coroutine.create(function()
		out = table.pack(f())
	end)
	local old = now
	now = context
	owner[thread] = context
	local ok, bad = coroutine.resume(thread)
	now = old
	if not ok then
		error(bad, 0)
	end
	W.launch()
	if not out then
		return "it waits for something and goes on by itself. What it prints is in the log"
	end
	if out.n == 0 then
		return nil
	end
	local told = {}
	for i = 1, out.n do
		local v = out[i]
		told[i] = if type(v) == "number" or type(v) == "boolean" or type(v) == "string" then v else text_of(v)
	end
	return if out.n == 1 then told[1] else told
end
return W
