local Controls = require("controls")

-- One weapon in the hand that turns into any of the four.
local Weapon = { number = 1 }

local KINDS = {
	{ kind = "HeatBeam", look = "heat beam", name = "Heat beam" },
	{ kind = "Laser", look = "cutting laser", name = "Cutting laser" },
	{ kind = "Plasma", look = "plasma cannon", name = "Plasma cannon" },
	{ kind = "Thermite", look = "thermite launcher", name = "Thermite launcher" },
}

function Weapon:start()
	self.rest = self.entity.position
	self.raise, self.step = 0, 0
end

function Weapon:choose(number)
	number = (number - 1) % #KINDS + 1
	if number == self.number then
		return
	end
	self.number = number
	local chosen = KINDS[number]
	self.entity:set("MeltWeapon", { kind = chosen.kind })
	self.entity:set("MeshRenderer", { mesh = chosen.look, material = chosen.look })
	self.raise = 1
	audio.play("click", { volume = 0.4, pitch = 0.8 })
end

function Weapon:name()
	return KINDS[self.number].name
end

function Weapon:update(dt)
	local number, further = Controls.weapon()
	if number or further ~= 0 then
		self:choose(number or self.number + further)
	end
	melt.hold(self.entity, Controls.held.Fire == true)

	-- Comes up from below after a change, and swings with every step.
	self.raise = math.max(0, self.raise - dt * 5)
	local walking = find("Player").grounded and Controls.move():length() or 0
	self.step = self.step + dt * 9 * walking
	local swing = vec(math.cos(self.step * 0.5) * 0.008, math.sin(self.step) * 0.006) * walking
	-- Nearer to the middle on a phone that is held upright.
	local screen = ui.size()
	local rest = vec(self.rest.x * math.min(1, screen.x / screen.y), self.rest.y, self.rest.z)
	self.entity.position = rest + swing - vec(0, self.raise * self.raise * 0.25, 0)
end

return Weapon
