// What every shader gets: the camera, lights, images and materials, and what goes from
// corners to pixels.

struct PointLight {
    position_range: vec4<f32>,
    color: vec4<f32>,         // color, where the cone of a spotlight begins to fade
    aim: vec4<f32>,           // where a spotlight shines, where its cone ends, as cosines
};

// Shines on sprites, see light_2d.rs.
struct FlatLight {
    place: vec4<f32>,         // position, range
    color: vec4<f32>,         // color, how many layers it reaches
    way: vec4<f32>,           // where a sun shines, height, it is a sun
    shade: vec4<f32>,         // how dark shadows are, softness, length, depth of light in things
};

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>, // into the shadow maps, in meters
    shadow_maps: array<vec4<f32>, 4>, // middle, one by the reach (0 for none), bias
    camera: vec4<f32>,        // position, time
    sun_direction: vec4<f32>, // towards the sun, shadows on
    sun_color: vec4<f32>,
    sky: vec4<f32>,           // color, target needs sRGB encoding
    horizon: vec4<f32>,       // color, fog density
    counts: vec4<f32>,        // lamps, ambient, presences, the camera may be under water
    shadows: vec4<f32>,       // size of a shadow pixel, softness, strength, scene color can be read
    occlusion: vec4<f32>,     // strength, radius, scene depth can be read, openness can be read
    relief: vec4<f32>,        // steps into height maps, steps to the sun, how far away, how deep
    seams: vec4<f32>,         // how far edges blend, directions, steps, pixels per meter at distance 1
    depth: vec4<f32>,         // turns a stored depth into a distance, see view_depth
    water: vec4<f32>,         // height of the surface, how far one sees, light pattern, there is water
    water_area: vec4<f32>,    // lowest x and z, highest x and z
    water_color: vec4<f32>,
    water_deep: vec4<f32>,
    water_waves: vec4<f32>,   // height, speed and size of the waves
    trails: vec4<f32>,        // middle x and z, width, there are trails
    look: vec4<f32>,          // exposure, contrast, saturation, temperature
    look_glow: vec4<f32>,     // bloom, bloom threshold, vignette, fade
    look_grain: vec4<f32>,    // grain, the look changes the picture, low-poly style, smooth stairs
    sky_clouds: vec4<f32>,    // how much is covered, softness, size, speed
    sky_light: vec4<f32>,     // clouds in the light, stars
    sky_shade: vec4<f32>,     // clouds in the shade, northern lights
    sky_glow: vec4<f32>,      // color around a low sun, strength
    sky_more: vec4<f32>,      // size of the sun, it is a moon, looks into clouds, brightness of the picture
    sky_image: vec4<f32>,     // how far the picture is turned, 0 to 1; draws into an image
    plants: vec4<f32>,        // how many meters away plants begin to thin out, zero if they never do
    detail: vec4<f32>,        // water and snow: 0 low, 1 medium, 2 high; share of the blades of grass, the picture keeps true light
    presences: array<vec4<f32>, 8>, // position, radius
    flat_light: vec4<f32>,    // light on sprites from everywhere, there is light for sprites
    flat_counts: vec4<f32>,   // lights for sprites, their first row in extra_map, own shaders can read scene_color
    flat_lights: array<FlatLight, 16>,
    around: array<vec4<f32>, 6>, // where each side of extra_map was seen from, it is there
    mirror: array<vec4<f32>, 3>, // the plane of the flat mirror; where its image is in extra_map; how far one may be from the plane, it is there
    light_above: vec4<f32>,   // light from everywhere on what faces up, light is shown as it is, without the curve of film
    light_below: vec4<f32>,   // and on what faces down, how many pixels high a letter is if the picture is made of them
    fog: vec4<f32>,           // how it grows: 0 usual, 1 squared, 2 between two distances; its numbers; the light above and below is not from the sky
    bounce_low: vec4<f32>,    // where bounced light is known: the lowest corner, how strong it is
    bounce_size: vec4<f32>,   // one by the size of that, how far into the open surfaces look for it
    mirrored: array<vec4<f32>, 3>, // what smooth things mirror in place of the sky: from above, the horizon and below; it is there, light of the image that is mirrored, or of the picture of the sky
    lens: vec4<f32>,          // how much it blurs, where it is sharp or 0 for the middle, how much the eye adapts, below 0 without a meter
    air: vec4<f32>,           // how much light a meter of air sends on, how many looks, it was looked for
    pixels: vec4<f32>,        // pixel art: how often it is enlarged or 0, where its corner is in the window
};

struct Material {
    color: vec4<f32>,
    color2: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
    options: vec4<f32>,       // cutout limit, unlit (2: with tone mapping), see-through, has a color image
    outline: vec4<f32>,       // color, width
    uv: vec4<f32>,            // how often images repeat, how far they are moved
    slant: vec4<f32>,         // turns images: across for down, down for across, planes that cut it, 1: shadows never fall on it, 2: nor is it in fog
    cuts: array<vec4<f32>, 4>, // what is below one of these is left out
    bumps: vec4<f32>,         // how strong the normal map is across and down, how much shines along strands, how long hairs are that lie along the surface
    fur: vec4<f32>,           // length, hairs per meter, thickness, curl; see fur.rs
    fur_lay: vec4<f32>,       // which way hairs are combed, wind
    fur_look: vec4<f32>,      // how dark it is between them, tufts, shine, how much the tips differ
    fur_tips: vec4<f32>,      // what the color is multiplied with there, height_texture says how long hairs are
};

// All lamps that shine into the picture, and which of them reach into each
// slice of the space around the camera, see lamps.rs.
struct Lamps {
    each: array<PointLight, 256>,
    slices: array<vec4<u32>, 240>, // two for each of 40 slices along x, y and z
};

@group(0) @binding(16) var<uniform> lamps: Lamps;
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var bone_texture: texture_2d<f32>; // random numbers, then three texels per bone
// Solid things, drawn before the picture. Read as plain numbers through a
// sampler that does not blend, which is the one way WebGL2 gives them out.
@group(0) @binding(4) var scene_depth: texture_2d<f32>;
@group(0) @binding(7) var depth_sampler: sampler;
@group(0) @binding(8) var occlusion_map: texture_2d<f32>; // how open each pixel is
// The picture of everything solid that does not mirror, finished and ready to
// show. Water and shiny surfaces are drawn after it and read it.
@group(0) @binding(9) var scene_color: texture_2d<f32>;
// Which thing every pixel of the scene depth belongs to, as two bytes, and how
// much it blends into others. All zero where nothing blends.
@group(0) @binding(10) var object_map: texture_2d<f32>;
@group(0) @binding(5) var trail_map: texture_2d<f32>;     // pressed snow in red, piled snow in green
@group(0) @binding(6) var trail_sampler: sampler;
@group(0) @binding(12) var sky_map: texture_2d<f32>;      // a picture of the whole sky
@group(0) @binding(13) var sky_sampler: sampler;

// Where the rays of the lights for sprites enter the first thing and leave it,
// and the same for the next ray.
// Without such lights, what is around the camera instead: six sides in two rows,
// with the distance in alpha, see around.rs, and below them the image of a flat
// mirror, see mirror.rs. Browsers have no room for both.
@group(0) @binding(14) var extra_map: texture_2d<f32>;

// Light that bounces around: for each place of a grid, what falls on something
// there that faces along x, against it, along y and so on, above each other. Alpha
// is how much of that is seen sky. See bounce/mod.rs.
@group(0) @binding(17) var bounce_map: texture_3d<f32>;

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var color_texture: texture_2d<f32>;
@group(1) @binding(2) var color_sampler: sampler;
@group(1) @binding(3) var normal_texture: texture_2d<f32>;
@group(1) @binding(4) var surface_texture: texture_2d<f32>; // shading, roughness, metal
@group(1) @binding(5) var emissive_texture: texture_2d<f32>;
@group(1) @binding(6) var height_texture: texture_2d<f32>; // white is high

struct VertexIn {
    @location(0) position: vec3<f32>,
    // See `unfold`.
    @location(1) normal: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(9) color: vec4<f32>,
};

struct InstanceIn {
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) color: vec4<f32>,
    // Part of the picture for sprites. For meshes: first bone, number of the
    // thing in two bytes, how much it blends.
    @location(8) region: vec4<f32>,
};

struct BonesIn {
    @location(10) bones: vec4<u32>,
    @location(11) weights: vec4<f32>,
};

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Centroid keeps edge pixels from reading past the image and wrapping around.
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    // Where the object is.
    @location(4) origin: vec3<f32>,
    // The same place on the image as `uv`, but where `world` is.
    @location(5) spot: vec2<f32>,
};

// Set for each program: what the scene has none of is left out, see features.rs.
// One number for all of it, because of how wgpu compares programs.
override PARTS: u32 = 65551u;
override HAS_CLOUDS: bool = (PARTS & 1u) != 0u;
override HAS_WATER: bool = (PARTS & 2u) != 0u;
override HAS_BOUNCE: bool = (PARTS & 4u) != 0u;
override HAS_MIRRORS: bool = (PARTS & 8u) != 0u;
// Everything about bumps of the ground.
override SHOWS_RELIEF: bool = (PARTS & 16u) != 0u;
// The program is for one kind of ground: the bits above say which, see `GroundParts`.
override KNOWS_GROUND: bool = (PARTS & 32u) != 0u;
// Can mirror the surroundings that a page for three.js brings.
override MIRRORS_PICTURE: bool = (PARTS & 65536u) != 0u;
// Never smooth enough for mirror images or clouds.
override IS_MATT: bool = (PARTS & 32768u) != 0u;
