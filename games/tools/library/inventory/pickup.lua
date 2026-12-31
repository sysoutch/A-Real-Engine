-- Something that lies on the ground and goes into the inventory of the player who
-- comes near. What does not fit stays.
local Pickup = {
	item = "Healing potion", -- the name of an object in items.prefab.ron
	count = 1,
	who = "Player", -- who may take it
	inventory = "Inventory", -- the object where it goes
	reach = 1.3, -- in meters
	turn = 45, -- degrees per second
}

local HIGH = 2 -- how far above or below the player it may be, in meters
local READY = 0.1 -- seconds until the inventory has answered, also one in another language
local AWAY = 1.3 -- so many times the reach is far enough to come back for it

function Pickup:start()
	self.home = self.entity.position
	self.clock = 0
	-- The same each time the scene starts, so a saved game knows what was taken.
	local place = self.entity.world_position
	self.id = self.id or ("%s %.1f %.1f %.1f"):format(scene.name(), place.x, place.y, place.z)
end

-- The inventory dropped it. The player is still there, so it waits until they go.
function Pickup:dropped(id, item, count)
	self.id, self.item, self.count, self.waits = id, item, count, true
end

-- What the inventory left here.
function Pickup:keep(count)
	self.asked = false
	if count > 0 then
		self.count, self.waits = count, true
		return
	end
	self.gone = true
	self.entity:destroy()
end

function Pickup:update(dt)
	local bag = find(self.inventory)
	if self.gone or not bag then
		return
	end
	if not self.known then
		self.known = true
		bag:send("found", self.entity, self.id)
	end
	self.clock = self.clock + dt
	local player = find(self.who)
	if not player then
		return
	end
	local flat = player:get("Dimension") == "D2"
	if flat then
		self:show_flat()
	else
		self.entity:turn(vec(0, self.turn * dt, 0))
		self.entity.position = self.home + vec(0, math.sin(self.clock * 2) * 0.05, 0)
	end
	local way = player.world_position - self.entity.world_position
	local high = flat and 0 or math.abs(way.y)
	local far = flat and vec(way.x, way.y):length() or vec(way.x, 0, way.z):length()
	if self.waits then
		self.waits = far < self.reach * AWAY and high < HIGH
	elseif not self.asked and self.clock > READY and far < self.reach and high < HIGH then
		self.asked = true
		bag:send("offer", self.entity, self.id, self.item, self.count)
	end
end

-- In 2D, the icon of the item is there instead of a model.
function Pickup:show_flat()
	if self.sign then
		return
	end
	for _, part in ipairs(self.entity.children) do
		part.active = false
	end
	self.sign = spawn("library/inventory/sign.prefab.ron")
	self.sign.parent = self.entity
	find(self.inventory):send("name_sign", self.sign, self.item)
end

return Pickup
