-- Everything that happens to a part inside of the gallery arrives here, because
-- the gallery is around all of them. The line at the bottom says what it was.
local Gallery = {}

function Gallery:say(text)
	find("Foot").text = text
end

function Gallery:on_click(part)
	self:say(part.name .. " was pressed")
end

function Gallery:on_change(part, value)
	self:say(part.name .. " is at " .. math.floor(value * 100 + 0.5) .. " %")
end

function Gallery:on_toggle(part, on)
	self:say(part.name .. " is " .. (on and "on" or "off"))
end

function Gallery:on_choose(part, index, text)
	if part.name == "Theme" then
		ui.theme(text)
	end
	self:say(part.name .. ": " .. text)
end

-- What is written in a password field is nobody's business.
local function readable(field, text)
	return field.name == "Password field" and #text .. " letters" or text
end

function Gallery:on_type(field, text)
	self:say(field.name .. ": " .. readable(field, text))
end

function Gallery:on_submit(field, text)
	self:say(field.name .. " is done with: " .. readable(field, text))
end

function Gallery:on_close(window)
	self:say(window.name .. " was closed")
end

return Gallery
