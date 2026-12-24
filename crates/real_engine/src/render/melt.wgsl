// ------------------------------------------------------------- melting rock

// A usual lit surface that heat changes, see the crate `real_melt`. This follows
// terrain.wgsl and uses what is there. Every corner of its meshes brings what
// the heat did to it: how hot it is; whether it was inside of the rock, and in
// the upper half how deep; how scorched, and in the upper half how glassy; and
// how hot it is right below. `color2` is the rock inside, and `extra.y` how
// strong it glows. With `extra.w` its skin is made of the same broken stone,
// which `Surface::Rock` is without any heat. `extra.z` stays zero: with it,
// `lit_surface` would take the stone for a height image.
//
// The height image holds broken stone: which way its bumps face in red and
// green, how far the next crack is in blue, and how bright it is in alpha.

struct MeltIn {
    @location(10) heat: vec4<f32>,
};

struct MeltVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) origin: vec3<f32>,
    @location(5) spot: vec2<f32>,
    @location(6) heat: vec4<f32>,
    // The place on the object in meters, so cracks move along with it, and
    // where its three directions point.
    @location(7) at: vec3<f32>,
    @location(8) way_x: vec3<f32>,
    @location(9) way_y: vec3<f32>,
    @location(10) way_z: vec3<f32>,
};

@vertex
fn vs_melt(v: VertexIn, i: InstanceIn, melt: MeltIn) -> MeltVaryings {
    return rock_varyings(v, i, melt.heat);
}

// For things that are only made of the same stone.
@vertex
fn vs_rock(v: VertexIn, i: InstanceIn) -> MeltVaryings {
    return rock_varyings(v, i, vec4<f32>(0.0));
}

fn rock_varyings(v: VertexIn, i: InstanceIn, heat: vec4<f32>) -> MeltVaryings {
    let m = model_matrix(i);
    let usual = mesh_varyings(v, i, m);
    let size = max(vec3<f32>(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz)), vec3<f32>(1e-6));
    var out: MeltVaryings;
    out.clip = usual.clip;
    out.world = usual.world;
    out.normal = usual.normal;
    out.uv = usual.uv;
    out.color = usual.color;
    out.origin = usual.origin;
    out.spot = usual.spot;
    out.heat = heat;
    out.at = v.position * size;
    out.way_x = m[0].xyz / size.x;
    out.way_y = m[1].xyz / size.y;
    out.way_z = m[2].xyz / size.z;
    return out;
}

fn melt_varyings(in: MeltVaryings) -> Varyings {
    var out: Varyings;
    out.clip = in.clip;
    out.world = in.world;
    out.normal = in.normal;
    out.uv = in.uv;
    out.color = in.color;
    out.origin = in.origin;
    out.spot = in.spot;
    return out;
}

// From a dark red over orange to nearly white.
fn heat_color(share: f32) -> vec3<f32> {
    let low = vec3<f32>(0.75, 0.02, 0.012);
    let middle = vec3<f32>(1.0, 0.17, 0.03);
    let high = vec3<f32>(1.0, 0.60, 0.26);
    return mix(mix(low, middle, smoothstep(0.0, 0.42, share)), high, smoothstep(0.42, 1.0, share));
}

// The skin of a rock: large broken faces with finer ones on them, paler where
// it sticks out and with darker layers.
fn stone_skin(in: MeltVaryings, usual: LitSurface, g: TerrainView, stone: TerrainMap) -> LitSurface {
    var s = usual;
    let broad = fbm(in.at.xz * 0.5 + in.at.y * 0.31);
    let layer = noise(vec2<f32>(in.at.y * 1.9 + broad * 2.0, 3.7)) - 0.5;
    var tone = stone.tone * 0.42 + layer * 0.22 + (broad - 0.5) * 0.4;
    var bump = stone.bump;
    if globals.detail.x > 0.5 && !low_poly() {
        let fine = terrain_map(TERRAIN_TURF, g, 3.1);
        tone += fine.tone * 0.25;
        bump = bump * 0.9 + fine.bump * 0.5;
    }
    let crack = 1.0 - smoothstep(0.0, 0.07, stone.height);
    s.base = vec4<f32>(s.base.rgb * clamp(1.0 + tone, 0.35, 1.8) * (1.0 - crack * 0.4), s.base.a);
    s.shading *= 1.0 - crack * 0.35;
    if !low_poly() {
        var turned = in.way_x * bump.x + in.way_y * bump.y + in.way_z * bump.z;
        turned -= s.geometric * dot(turned, s.geometric);
        s.n = normalize(s.geometric + turned * 0.9 * material.params.z);
    }
    return s;
}

// Hot rock never shines quite evenly.
fn melt_flicker(at: vec3<f32>) -> f32 {
    let time = globals.camera.w;
    return 0.88 + 0.24 * noise(vec2<f32>(at.x + at.y * 1.7, at.z - at.y * 1.3) * 3.1 + vec2<f32>(time * 0.9, time * 1.7));
}

@fragment
fn fs_melt(in: MeltVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let usual = melt_varyings(in);
    var s = lit_surface(usual, front);
    var g: TerrainView;
    let is_stone = material.extra.w > 0.5;
    g.at = in.at * 0.4 / select(1.0, max(material.params.w, 0.05), is_stone);
    g.step_x = dpdx(g.at);
    g.step_y = dpdy(g.at);
    let is_touched = in.heat.y + in.heat.z + in.heat.w > 0.006;
    if (is_touched || is_stone) && material.options.y < 0.5 {
        let facing = vec3<f32>(
            dot(s.geometric, in.way_x), dot(s.geometric, in.way_y), dot(s.geometric, in.way_z));
        var sides = pow(abs(facing), vec3<f32>(5.0));
        sides = max(sides / max(sides.x + sides.y + sides.z, 1e-6) - 0.05, vec3<f32>(0.0));
        g.sides = sides / max(sides.x + sides.y + sides.z, 1e-6);
        let stone = terrain_map(TERRAIN_TURF, g, 1.0);
        let grain = clamp(stone.tone * 0.5 + 0.5, 0.0, 1.0);

        if is_stone {
            s = stone_skin(in, s, g, stone);
        }

        let inner = smoothstep(0.15, 0.85, in.heat.y * 2.0 + (grain - 0.5) * 0.5);
        let deep = clamp(in.heat.y * 2.0 - 1.0, 0.0, 1.0);
        let scorch = clamp(in.heat.z * 2.0, 0.0, 1.0);
        let glass = clamp(in.heat.z * 2.0 - 1.0, 0.0, 1.0);
        let surface_heat = in.heat.x * 3.0;
        // Heat from below comes up along the cracks. Only a little of it lights
        // the whole surface, or it would look like a soft lamp.
        let below = in.heat.w * 2.7;
        let vein_heat = max(surface_heat, below * mix(0.85, 1.15, grain));
        let heat = max(surface_heat, below * 0.3);

        // Cracks open while the rock gets hot.
        let gap = stone.height;
        let crack = 1.0 - smoothstep(0.0, 0.13, gap);
        let open = min(vein_heat, 1.0);
        var vein = 1.0 - smoothstep(0.0, 0.13 * (1.0 + open * 2.5), gap + (grain - 0.5) * 0.1);
        var fine = stone;
        if globals.detail.x > 0.5 {
            fine = terrain_map(TERRAIN_TURF, g, 2.7);
            let small = 1.0 - smoothstep(0.0, 0.1 * (1.0 + open * 2.0), fine.height);
            vein = max(vein, small * clamp(vein_heat * 1.4, 0.0, 1.0) * 0.8);
        }

        var base = mix(s.base.rgb, material.color2.rgb * mix(0.62, 1.3, grain), inner);
        base *= mix(1.0, 0.6, crack * max(inner, scorch));
        // Burned: dark and a little red, more so in the deep.
        let soot = scorch * mix(0.8, 1.0, grain);
        base = mix(base, base * mix(vec3<f32>(0.42, 0.24, 0.20), vec3<f32>(0.24, 0.12, 0.10), deep), soot);
        base *= 1.0 - 0.75 * min(heat, 1.0);
        s.base = vec4<f32>(base, s.base.a);
        s.metallic *= 1.0 - max(inner, scorch);
        let burned = mix(0.92, 0.46, glass * (0.4 + 0.6 * grain));
        s.roughness = mix(s.roughness, burned, max(inner, scorch));

        if !low_poly() {
            let rough = max(inner, scorch * 0.45) * (1.0 - glass * 0.5);
            let bump = stone.bump * 0.85 + fine.bump * 0.35;
            var turned = in.way_x * bump.x + in.way_y * bump.y + in.way_z * bump.z;
            turned -= s.geometric * dot(turned, s.geometric);
            s.n = normalize(mix(s.n, normalize(s.geometric + turned), rough));
        }

        let glow_heat = max(heat, vein_heat * vein);
        let share = clamp(glow_heat / 2.5, 0.0, 1.0);
        let in_cracks = vein * smoothstep(0.02, 0.35, vein_heat);
        let all_over = smoothstep(0.3, 1.2, heat) * mix(0.55, 1.0, grain);
        let glow = clamp(max(in_cracks, all_over), 0.0, 1.0);
        let energy = min(glow_heat, 1.0) * (0.25 + 3.0 * share * share);
        let flicker = melt_flicker(in.at);
        var light = heat_color(min(share + crack * 0.12, 1.0)) * glow * energy * (1.0 + deep * 0.5);
        // The wall of a hot hole shines like a furnace.
        light += heat_color(share) * deep * min(heat * 2.0, 1.0) * 0.08;
        // A few embers stay in the cracks.
        light += vec3<f32>(0.75, 0.02, 0.012) * crack * scorch * 0.012 * (1.0 - glow);
        s.glow = s.glow * (1.0 - max(inner, scorch)) + light * flicker * 14.0 * material.extra.y;
        // Little light from outside finds its way into a hole.
        s.shading *= mix(1.0, 0.3, max(deep, inner * 0.45));
    }
    return lit_picture(usual, s);
}

// For the quality "Lowest", and drivers that refuse the program above. One
// look at the broken stone, from one side.
@fragment
fn fs_melt_simple(in: MeltVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let n = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let is_stone = material.extra.w > 0.5;
    let facing = vec3<f32>(dot(n, in.way_x), dot(n, in.way_y), dot(n, in.way_z));
    let at = surface_uv(in.at, facing) * 0.4 / select(1.0, max(material.params.w, 0.05), is_stone);
    let stone = textureSample(height_texture, color_sampler, at);
    let inner = clamp(in.heat.y * 2.0, 0.0, 1.0);
    let scorch = clamp(in.heat.z * 2.0, 0.0, 1.0);

    var base = textureSample(color_texture, color_sampler, in.uv).rgb * material.color.rgb * in.color.rgb;
    base = mix(base, material.color2.rgb, inner);
    base *= mix(1.0, mix(0.6, 1.3, stone.a), select(max(inner, scorch), 1.0, is_stone));
    base *= mix(vec3<f32>(1.0), vec3<f32>(0.34, 0.2, 0.17), scorch);

    // Heat from below shows in the cracks.
    let below = in.heat.w * 2.7 * mix(1.0, 0.25, smoothstep(0.0, 0.15, stone.b));
    let heat = max(in.heat.x * 3.0, below);
    let share = clamp(heat / 2.5, 0.0, 1.0);
    let bright = min(heat, 1.0) * smoothstep(0.1, 1.0, heat) * (0.2 + 2.0 * share);
    let glow = heat_color(share) * bright * 5.0 * material.extra.y
        + textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;

    base *= 1.0 - 0.75 * min(heat, 1.0);
    let lit = max(dot(n, globals.sun_direction.xyz), 0.0) * shadow(in.world, n);
    // Little light from outside finds its way into a hole.
    let light = (simple_light(base, n, lit) + simple_lamps(base, n, in.world)) * mix(1.0, 0.5, inner);
    return vec4<f32>(simple_fog(light + glow, in.world), 1.0);
}
