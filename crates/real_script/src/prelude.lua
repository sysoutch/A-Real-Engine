-- Everything about Lua scripts that is easier to do in Lua. Runs once, before
-- any script. `items` lists the functions of the engine, and `ops` the internal
-- ones. Returns what the engine calls.
local items, ops = ...
local host -- set anew each time scripts run

local load, setmetatable, getmetatable, rawget = load, setmetatable, getmetatable, rawget
local type, pairs, ipairs, tostring, tonumber = type, pairs, ipairs, tostring, tonumber
local error, pcall, xpcall, select = error, pcall, xpcall, select
local resume, status, yield, isyieldable, create_thread =
	coroutine.resume, coroutine.status, coroutine.yield, coroutine.isyieldable, coroutine.create
local traceback = debug and debug.traceback
local sqrt = math.sqrt

-- Scripts cannot reach the computer's files or programs.
for _, name in ipairs({ "load", "loadstring", "loadfile", "dofile", "io", "os", "debug", "package" }) do
	_G[name] = nil
end

---------------------------------------------------------------------- vectors

local Vec = {}
Vec.__index = Vec
Vec.__name = "vector"

local function vec(x, y, z)
	return setmetatable({ x = x or 0, y = y or 0, z = z or 0 }, Vec)
end

function Vec.__add(a, b)
	return vec(a.x + b.x, a.y + b.y, a.z + b.z)
end
function Vec.__sub(a, b)
	return vec(a.x - b.x, a.y - b.y, a.z - b.z)
end
function Vec.__mul(a, b)
	if type(a) == "number" then
		return vec(a * b.x, a * b.y, a * b.z)
	elseif type(b) == "number" then
		return vec(a.x * b, a.y * b, a.z * b)
	end
	return vec(a.x * b.x, a.y * b.y, a.z * b.z)
end
function Vec.__div(a, b)
	if type(b) == "number" then
		return vec(a.x / b, a.y / b, a.z / b)
	end
	return vec(a.x / b.x, a.y / b.y, a.z / b.z)
end
function Vec.__unm(a)
	return vec(-a.x, -a.y, -a.z)
end
function Vec.__eq(a, b)
	return a.x == b.x and a.y == b.y and a.z == b.z
end
function Vec.__tostring(a)
	return ("(%.3g, %.3g, %.3g)"):format(a.x, a.y, a.z)
end
function Vec:length()
	return sqrt(self.x * self.x + self.y * self.y + self.z * self.z)
end
function Vec:normalized()
	local length = self:length()
	return length > 0 and self / length or vec()
end
function Vec:dot(other)
	return self.x * other.x + self.y * other.y + self.z * other.z
end
function Vec:cross(other)
	return vec(
		self.y * other.z - self.z * other.y,
		self.z * other.x - self.x * other.z,
		self.x * other.y - self.y * other.x
	)
end
function Vec:distance(other)
	return (self - other):length()
end
-- The place that is `part` (0 to 1) of the way to `other`.
function Vec:lerp(other, part)
	return self + (other - self) * part
end
function Vec:limited(longest)
	local length = self:length()
	return length > longest and self * (longest / length) or self:copy()
end
function Vec:copy()
	return vec(self.x, self.y, self.z)
end

-- Turns an answer of the engine into a value. Vectors arrive as three numbers,
-- which is much faster than a table. Level 2 is the script, because functions
-- call this as their last step.
local function check(ok, value, y, z)
	if not ok then
		error(value, 2)
	elseif z then
		return setmetatable({ x = value, y = y, z = z }, Vec)
	end
	return value
end

---------------------------------------------------------------------- objects

local getters, setters, methods = {}, {}, {}
local Entity = { __name = "object" }
-- The same object is always the same table, so `==` works and tables can use
-- objects as keys.
local objects = setmetatable({}, { __mode = "v" })

local function entity(id)
	local object = objects[id]
	if not object then
		object = setmetatable({ id = id }, Entity)
		objects[id] = object
	end
	return object
end

function Entity.__index(object, key)
	local getter = getters[key]
	if getter then
		return check(host(getter, object.id))
	end
	local method = methods[key]
	if method then
		return method
	end
	error("objects have no `" .. tostring(key) .. "`", 2)
end
function Entity.__newindex(object, key, value)
	local setter = setters[key]
	if setter then
		if getmetatable(value) == Vec then
			return check(host(setter, object.id, value.x, value.y, value.z))
		end
		return check(host(setter, object.id, value))
	elseif getters[key] then
		error("`" .. key .. "` cannot be changed", 2)
	end
	error("objects have no `" .. tostring(key) .. "`. Keep your own values in self", 2)
end
function Entity.__tostring(object)
	local ok, name = host(getters.name, object.id)
	return ok and name or "(removed object)"
end

for index, item in ipairs(items) do
	local function call(...)
		return check(host(index, ...))
	end
	if item.kind == "get" then
		getters[item.name] = index
	elseif item.kind == "set" then
		setters[item.name] = index
	elseif item.kind == "method" then
		methods[item.name] = call
	else
		local group, name = item.name:match("^([^.]+)%.(.+)$")
		if group then
			_G[group] = _G[group] or {}
			_G[group][name] = call
		else
			_G[item.name] = call
		end
	end
end

-- Whether an object that was kept in a variable is still in the game.
function methods.exists(object)
	return (host(getters.name, object.id))
end

----------------------------------------------------------------------- errors

local function handler(problem)
	problem = tostring(problem)
	return traceback and traceback(problem, 2) or problem
end

-- One object with one script. `current` gets the blame if the engine has to
-- stop a script that runs too long.
local current

local function fail(state, problem)
	if not state.failed then
		state.failed = true
		host(ops.report, state.file, problem, entity(state.id))
	end
end

local function guarded(state, run, ...)
	local before = current
	current = state
	local ok, problem = xpcall(run, handler, ...)
	if not ok then
		fail(state, problem)
	end
	current = before
end

------------------------------------------------------------------------ files

local loaded = {} -- what each file returned
local users = {} -- which files required each file
local loading = {} -- files being loaded, by name and in order

local function load_file(file, text)
	if loaded[file] ~= nil then
		return loaded[file]
	end
	if loading[file] then
		error("`" .. file .. "` requires itself, directly or through other files", 0)
	end
	local chunk, problem = load(text, "@" .. file, "t")
	if not chunk then
		error(problem, 0)
	end
	loading[file] = true
	loading[#loading + 1] = file
	local ok, value = xpcall(chunk, handler)
	loading[#loading] = nil
	loading[file] = nil
	if not ok then
		error(value, 0)
	end
	if value == nil then
		value = true
	end
	loaded[file] = value
	return value
end

function require(name)
	local _, found = host(ops.source, name)
	if not found then
		error("there is no script named `" .. tostring(name) .. "`", 2)
	end
	local user = loading[#loading]
	if user then
		users[found.file] = users[found.file] or {}
		users[found.file][user] = true
	end
	return load_file(found.file, found.text)
end

----------------------------------------------------------------------- timers

-- What every script inherits.
local Script = {}
Script.__index = Script
local state_of = {} -- by instance

local function add_task(self, task)
	local state = state_of[self]
	if not state then
		error("call this on self, with a colon", 3)
	end
	state.tasks = state.tasks or {}
	state.tasks[#state.tasks + 1] = task
	return task
end

function Script:after(seconds, run)
	return add_task(self, { left = seconds, run = run })
end
function Script:every(seconds, run)
	return add_task(self, { left = seconds, every = seconds, run = run })
end
function Script:task(run)
	return add_task(self, { left = 0, thread = create_thread(run) })
end

-- How far a change is, from the part of the time that has passed.
local eases = {
	linear = function(t)
		return t
	end,
	smooth = function(t)
		return t * t * (3 - 2 * t)
	end,
	["in"] = function(t)
		return t * t * t
	end,
	out = function(t)
		return 1 - (1 - t) ^ 3
	end,
	-- Goes a little too far and comes back.
	back = function(t)
		return 1 + 2.7 * (t - 1) ^ 3 + 1.7 * (t - 1) ^ 2
	end,
	bounce = function(t)
		for _, step in ipairs({ { 1, 0, 0 }, { 2, 1.5, 0.75 }, { 2.5, 2.25, 0.9375 }, { 2.75, 2.625, 0.984375 } }) do
			if t <= step[1] / 2.75 then
				local rest = t - step[2] / 2.75
				return 7.5625 * rest * rest + step[3]
			end
		end
		return 1
	end,
}

-- Calls `run` every frame with a number that goes from 0 to 1.
function Script:tween(seconds, run, options)
	options = options or {}
	local ease = eases[options.ease or "smooth"]
	if not ease then
		error("there is no ease named `" .. tostring(options.ease) .. "`", 2)
	end
	return add_task(self, { left = 0, seconds = seconds, passed = 0, ease = ease, run = run, done = options.done })
end

function Script:cancel(task)
	task.cancelled = true
end

function wait(seconds)
	if not isyieldable() then
		error("wait only works inside self:task(function() ... end)", 2)
	end
	return yield(seconds or 0)
end

-- Returns whether the task goes on.
local function step(state, task, delta)
	if task.cancelled then
		return false
	end
	if task.ease then
		task.passed = task.passed + delta
		local over = task.passed >= task.seconds
		guarded(state, task.run, over and 1 or task.ease(task.passed / task.seconds))
		if over and task.done and not task.cancelled then
			guarded(state, task.done, state.self)
		end
		return not over
	end
	task.left = task.left - delta
	if task.left > 0 then
		return true
	end
	if not task.thread then
		guarded(state, task.run, state.self)
		if task.every then
			-- After a long frame, skip what was missed.
			task.left = math.max(task.left + task.every, 0)
		end
		return task.every ~= nil
	end
	local before = current
	current = state
	local ok, seconds = resume(task.thread, state.self)
	if not ok then
		local problem = tostring(seconds)
		fail(state, traceback and traceback(task.thread, problem) or problem)
	end
	current = before
	task.left = tonumber(seconds) or 0
	return status(task.thread) ~= "dead"
end

local function run_tasks(state, delta)
	local tasks = state.tasks
	if not tasks then
		return
	end
	state.tasks = nil -- new ones are added to a fresh list meanwhile
	local kept = {}
	for _, task in ipairs(tasks) do
		if state.failed or step(state, task, delta) then
			kept[#kept + 1] = task
		end
	end
	for _, task in ipairs(state.tasks or {}) do
		kept[#kept + 1] = task
	end
	state.tasks = #kept > 0 and kept or nil
end

------------------------------------------------- fields for the inspector

-- A field for another object, which is chosen in the inspector. The script
-- finds the object itself in it, or nil: `target = object()`. With a name, it is
-- that object as long as nobody chooses another one: `object("Player")`.
local Slot = {}
local slots = {} -- by class, then by field

function _G.object(name)
	if name ~= nil and type(name) ~= "string" then
		error("object needs the name of an object, or nothing", 2)
	end
	return setmetatable({ name = name }, Slot)
end

-- A field for what should happen, which is chosen in the inspector:
-- `opened = event()`. The script says when: `self.opened:fire()`.
local Event = {}
Event.__index = Event

function _G.event()
	return setmetatable({ calls = {} }, Event)
end

function Event:fire(...)
	for _, call in ipairs(self.calls) do
		if call.object and call.object.exists then
			if call.has_value then
				call.object:send(call["function"], call.value)
			else
				call.object:send(call["function"], ...)
			end
		end
	end
end

-- Without this, `self.target` would be the slot and not nil.
local function take_slots(class)
	slots[class] = slots[class] or {}
	for name, value in pairs(class) do
		if type(value) == "table" and getmetatable(value) == Slot then
			slots[class][name] = value
			class[name] = nil
		end
	end
end

-------------------------------------------------------------- scripts, objects

local classes = {} -- by file, `false` while broken
local broken = {} -- files whose newest version does not work
local by_object = {} -- lists of states, by object id
local order = {} -- all states, oldest first
local resting = {} -- objects that are not active, by id

local function class_of(file)
	if classes[file] ~= nil then
		return classes[file]
	end
	local _, found = host(ops.source, file)
	local ok, class
	if found then
		ok, class = pcall(load_file, file, found.text)
	else
		class = "there is no such file"
	end
	if ok and type(class) ~= "table" then
		ok, class = false, file .. ": a script has to end with `return` and the name of its table"
	end
	if not ok then
		broken[file] = true
		classes[file] = false
		host(ops.report, file, class)
		return false
	end
	broken[file] = nil
	classes[file] = class
	class.__index = class
	-- Find the end of the chain, in case it already builds on another script.
	local last = class
	for _ = 1, 32 do
		if last ~= Script then
			take_slots(last)
		end
		local meta = getmetatable(last)
		if meta == Script or last == Script then
			return class
		elseif not meta or type(rawget(meta, "__index")) ~= "table" then
			break
		end
		last = meta.__index
	end
	if not getmetatable(last) then
		setmetatable(last, Script)
	end
	return class
end

local function copy(value)
	if type(value) ~= "table" or getmetatable(value) == Entity then
		return value
	end
	local new = {}
	for key, inner in pairs(value) do
		new[key] = copy(inner)
	end
	return setmetatable(new, getmetatable(value))
end

-- Tables in the class would otherwise be shared by all objects.
local function add_tables(self, class)
	for key, value in pairs(class) do
		if type(value) == "table" and key ~= "__index" and rawget(self, key) == nil then
			self[key] = copy(value)
		end
	end
end

local function make(state, class)
	local self = setmetatable({ entity = entity(state.id) }, class)
	add_tables(self, class)
	local values = state.values or {}
	for key, value in pairs(values) do
		local usual = class[key]
		if type(usual) == "table" and getmetatable(usual) == Event then
			value = setmetatable({ calls = type(value) == "table" and value or {} }, Event)
		end
		-- An event that is none any more has nothing to say.
		if type(value) ~= "table" or getmetatable(value) then
			self[key] = value
		end
	end
	local from = class
	for _ = 1, 32 do
		for key, slot in pairs(slots[from] or {}) do
			if values[key] == false then
				self[key] = nil
			elseif slot.name and rawget(self, key) == nil then
				local _, found = host(ops.link, self.entity, slot.name)
				self[key] = found
			end
		end
		local meta = getmetatable(from)
		from = meta and rawget(meta, "__index")
		if type(from) ~= "table" then
			break
		end
	end
	state.self = self
	state_of[self] = state
end

-- The scripts of an object. Created now if the object is new.
local function scripts(id)
	local list = by_object[id]
	if list then
		return list
	end
	local _, wanted = host(ops.scripts, entity(id))
	if not wanted then
		return {}
	end
	list = {}
	by_object[id] = list
	for _, item in ipairs(wanted) do
		local state = { file = item.file, id = id, values = item.values }
		list[#list + 1] = state
		order[#order + 1] = state
		local class = class_of(item.file)
		if class then
			make(state, class)
		end
	end
	return list
end

local function label(file)
	return (file:match("([^/]*)$"):match("^[^.]*"))
end

-- Another script of an object: `other:script("health"):hurt(5)`.
function methods.script(object, name)
	for _, state in ipairs(scripts(object.id)) do
		if state.self and (state.file == name or label(state.file) == name) then
			return state.self
		end
	end
	return nil
end

local camels = {} -- "open_door" as openDoor, in case a script writes it so

local function function_of(self, name)
	local found = self[name]
	if found == nil and type(name) == "string" then
		local camel = camels[name]
		if not camel then
			camel = name:gsub("_(%w)", string.upper)
			camels[name] = camel
		end
		found = self[camel]
	end
	return found
end

-- Calls a function in all scripts of an object that have it.
function methods.send(object, name, ...)
	for _, state in ipairs(scripts(object.id)) do
		local run = state.self and not state.failed and function_of(state.self, name)
		if run then
			guarded(state, run, state.self, ...)
		end
	end
	-- Scripts in other languages hear it a moment later.
	host(ops.send, object, name, ...)
end

function print(...)
	local parts = {}
	for index = 1, select("#", ...) do
		parts[index] = tostring((select(index, ...)))
	end
	host(ops.log, table.concat(parts, "  "), current and entity(current.id))
end
_G.vec = vec

--------------------------------------------------------------- for the engine

local engine = { vec = vec, entity = entity, vec_type = Vec, entity_type = Entity }
local position = 0 -- in `order`, to go on after a script was stopped

function engine.bind(run)
	host = run
end

function engine.create(ids)
	for _, object in ipairs(ids) do
		scripts(object.id)
	end
end

function engine.run(method, delta, from)
	for index = from, #order do
		position = index
		local state = order[index]
		if state.self and not state.failed and not resting[state.id] then
			if method == "start" then
				if not state.started then
					state.started = true
					local start = state.self.start
					if start then
						guarded(state, start, state.self)
					end
				end
			elseif state.started then
				if method == "update" then
					run_tasks(state, delta)
				end
				local run = state.self[method]
				if run and not state.failed then
					guarded(state, run, state.self, delta)
				end
			end
		end
	end
end

-- The engine stopped whatever was running. Returns where to go on.
function engine.blame(problem)
	if current then
		fail(current, problem)
		current = nil
	end
	-- Loading was interrupted as well.
	for index = #loading, 1, -1 do
		loading[loading[index]] = nil
		loading[index] = nil
	end
	return position + 1
end

-- Scripts of objects that are not active do nothing.
function engine.rest(ids)
	resting = {}
	for _, object in ipairs(ids) do
		resting[object.id] = true
	end
end

function engine.deliver(object, name, ...)
	if resting[object.id] then
		return
	end
	for _, state in ipairs(by_object[object.id] or {}) do
		local run = state.started and not state.failed and function_of(state.self, name)
		if run then
			guarded(state, run, state.self, ...)
		end
	end
end

-- Forgets objects that are gone.
function engine.drop(ids)
	local gone = {}
	for _, object in ipairs(ids) do
		by_object[object.id] = nil
		gone[object.id] = true
	end
	local kept = {}
	for _, state in ipairs(order) do
		if not gone[state.id] then
			kept[#kept + 1] = state
		elseif state.self then
			state_of[state.self] = nil
		end
	end
	order = kept
end

-- Loads changed files again, and those that use them.
function engine.reload(files)
	local old = {}
	local function mark(file)
		if not old[file] then
			old[file] = true
			for user in pairs(users[file] or {}) do
				mark(user)
			end
		end
	end
	for _, file in ipairs(files) do
		mark(file)
	end
	-- Whatever was wrong with these may be right now.
	for file in pairs(broken) do
		mark(file)
	end
	for file in pairs(old) do
		loaded[file] = nil
	end
	for file in pairs(old) do
		local previous = classes[file]
		if previous ~= nil then
			classes[file] = nil
			local class = class_of(file)
			if not class then
				-- Keep going with the version that worked.
				classes[file] = previous
			else
				for _, state in ipairs(order) do
					if state.file == file then
						state.failed = nil
						if state.self then
							setmetatable(state.self, class)
							add_tables(state.self, class)
						else
							make(state, class)
						end
					end
				end
				host(ops.log, file .. " was loaded again")
			end
		end
	end
end

-- What the editor offers to change. Names starting with _ are private.
function engine.properties(file)
	local class = class_of(file)
	if not class or broken[file] then
		return nil
	end
	local found = {}
	for name, slot in pairs(slots[class] or {}) do
		found[#found + 1] = { name = name, kind = "object", value = slot.name }
	end
	for name, value in pairs(class) do
		local kind = type(value)
		local simple = kind == "number" or kind == "boolean" or kind == "string"
		if type(name) == "string" and name:sub(1, 1) ~= "_" and (simple or getmetatable(value) == Vec) then
			found[#found + 1] = { name = name, value = value }
		elseif type(name) == "string" and kind == "function" then
			found[#found + 1] = { name = name, kind = "function" }
		elseif type(name) == "string" and name:sub(1, 1) ~= "_" and getmetatable(value) == Event then
			found[#found + 1] = { name = name, kind = "event" }
		end
	end
	return found
end

return engine
