-- Spikes that come out of the ground. Who touches them is told: its scripts get
-- `hurt(damage)`, if they have it. Without that, it is thrown back.
local Spikes = {
	out = 1.2, -- seconds
	hidden = 1.6, -- seconds
	ahead = 0, -- seconds that it is ahead of others
	damage = 1,
}

local QUICK = 0.12 -- seconds to come out

function Spikes:start()
	self.clock = self.ahead
	self.touching = {}
	self.open = 1
end

function Spikes:on_touch(other)
	self.touching[other.name] = other
	self:sting(other)
end

function Spikes:on_leave(other)
	self.touching[other.name] = nil
end

function Spikes:sting(other)
	if self.open > 0.5 or not other:get("CharacterController") then
		return
	end
	other:send("hurt", self.damage)
	local away = other.position - self.entity.position
	away.y = 0
	other.velocity = away:normalized() * 4 + vec(0, 5, 0)
end

function Spikes:update(dt)
	self.clock = self.clock + dt
	local at = self.clock % (self.hidden + self.out)
	local open = 1
	if at > self.hidden then
		open = math.max(1 - (at - self.hidden) / QUICK, 0)
	elseif self.clock > self.hidden + self.out then
		open = math.min(at / QUICK, 1)
	end
	if open == self.open then
		return
	end
	local came = self.open > 0.5 and open <= 0.5
	self.open = open
	self.entity:set("Prop", { open = open })
	if came then
		audio.play("library/spike-trap/spikes.wav", { position = self.entity.world_position })
		for _, other in pairs(self.touching) do
			self:sting(other)
		end
	end
end

return Spikes
