-- Describes an item. Each object in items.prefab.ron is one, and the name of the object is the
-- name of the item. For a new one, copy an object there and change its fields.
local Item = {
	about = "", -- a line about it
	icon = "package", -- one of phosphoricons.com
	color = vec(0.3, 0.3, 0.3), -- of the icon: red, green and blue from 0 to 1
	most = 10, -- how many fit into one slot
	does = "", -- the function that Use calls in the scripts of the player, such as heal
	amount = 1, -- what this function gets
	used_up = true, -- one is gone after each use
	pickup = "library/inventory/pickup.prefab.ron", -- what lies on the ground
}

return Item
