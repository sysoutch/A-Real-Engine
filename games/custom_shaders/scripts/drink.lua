-- A glass whose liquid shows a number, such as the health of a player.
local Drink = {
	sip = 0.2,  -- how much a click takes
	label = "", -- the name of a text that shows the number
}

local STIFF, CALM = 60, 2.2 -- how fast the liquid swings, and how soon it stops

function Drink:start()
	-- As full as in the editor, see "Shader values" of the liquid.
	self.full = self.entity:get_shader("fill")
	self.amount, self.shown = self.full, self.full
	self.lean, self.speed = vec(0, 0, 0), vec(0, 0, 0)
	self:show()
end

function Drink:show()
	self.entity:set_shader("fill", self.shown)
	self.entity:set_shader("tilt", { self.lean.x, self.lean.z })
	local label = self.label ~= "" and find(self.label)
	if label then
		label.text = tostring(math.floor(self.shown * 100 + 0.5))
	end
end

-- Called by game.lua.
function Drink:drink()
	self.amount = self.amount > 0.02 and math.max(self.amount - self.sip, 0) or self.full
	local angle = math.random() * 2 * math.pi
	self.speed = self.speed + vec(math.cos(angle), 0, math.sin(angle)) * 2.4
end

function Drink:update(dt)
	dt = math.min(dt, 1 / 30)
	self.shown = self.shown + (self.amount - self.shown) * math.min(dt * 5, 1)
	-- The surface swings around level like a pendulum.
	self.speed = self.speed - (self.lean * STIFF + self.speed * CALM) * dt
	self.lean = self.lean + self.speed * dt
	-- The glass leans against it, so the liquid stays level in the world.
	self.entity.rotation = vec(self.lean.z, 0, -self.lean.x) * 14
	self:show()
end

return Drink
