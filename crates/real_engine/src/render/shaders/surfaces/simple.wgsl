// Small stand-ins for the large surfaces.

// For the quality "Lowest", and for graphics drivers, mostly of phones, that
// refuse the large programs of the others. See `simpler` in pipelines.rs. They have to
// stay small. The one for the ground is also what other things mirror of ground
// with puddles.

@fragment
fn fs_ground_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let geometric = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let p = in.world.xz / max(material.params.x, 0.05);
    let sampled = textureSample(color_texture, color_sampler, in.uv);
    let seen = sampled.rgb * material.color.rgb;
    let has_image = material.options.w > 0.5;
    let turf = turf_at(seen, fbm(p * 0.33 + 3.0), in.spot, in.world.xz, 1.0);
    // Sand, stones and the like where a road lies.
    let has_road = material.extra.w > 0.5 && (!has_image || sampled.a > 0.5);
    let earth = select(material.color2.rgb, seen, has_image);
    let bare = select(earth, road_plain(material.extra.w), has_road);
    let green = select(material.color.rgb, seen, has_image);
    let base = mix(bare, green, select(turf, step(0.95, turf), has_road && has_image));
    // Blades on turf and grains on earth, until they would flicker.
    let near = 1.0 - smoothstep(8.0, 40.0, distance(globals.camera.xyz, in.world));
    let grain = noise(p * mix(19.0, 33.0, turf)) * 0.6 + noise(p * 9.0) * 0.4;
    let color = base * in.color.rgb * mix(1.0, mix(0.68, 1.22, grain), near);
    let lit = max(dot(geometric, globals.sun_direction.xyz), 0.0) * shadow(in.world, geometric);
    let light = simple_light(color, in.world, geometric, lit) + simple_lamps(color, geometric, in.world);
    return vec4<f32>(finish(light, in.world), 1.0);
}

fn simple_light(base: vec3<f32>, world: vec3<f32>, n: vec3<f32>, lit: f32) -> vec3<f32> {
    return base * (globals.sun_color.rgb * lit * 0.318 + light_around(world, n));
}

fn simple_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let fog = fog_share(world - globals.camera.xyz);
    return encode_target(store_light(mix(color, globals.horizon.rgb, fog)));
}

// What lamps add.
fn simple_lamps(base: vec3<f32>, n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let far = max(dot(offset, offset), 0.01);
        let ratio = far / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        sum += light.color.rgb * window * window * lamp_cone(light, offset) * max(dot(n, normalize(offset)), 0.0) / far;
    }
    return base * sum * 0.318;
}

fn simple(in: Varyings, front: bool, base: vec3<f32>, glow: vec3<f32>) -> vec3<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let n = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let lit = max(dot(n, globals.sun_direction.xyz), 0.0) * shadow_on(in.world, n);
    return simple_fog(simple_light(base, in.world, n, lit) + simple_lamps(base, n, in.world) + glow, in.world);
}

@fragment
fn fs_lit_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    base = vec4<f32>(base.rgb * below_fur(in.uv, in.world), base.a);
    if (material.options.x > 0.0 && base.a < material.options.x) || is_cut(in.world) {
        discard;
    }
    let alpha = select(1.0, base.a, material.options.z > 0.5);
    if material.options.y > 0.5 {
        return vec4<f32>(encode_target(unlit_color(base.rgb)), alpha);
    }
    let glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;
    return vec4<f32>(simple(in, front, base.rgb, glow), alpha);
}

@fragment
fn fs_snow_ice_simple(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let limit = 1.0 - material.params.x;
    let snow = smoothstep(limit - 0.07, limit + 0.07, normalize(in.normal).y);
    let base = mix(material.color2.rgb, material.color.rgb, snow) * in.color.rgb;
    return vec4<f32>(simple(in, front, base, vec3<f32>(0.0)), 1.0);
}

@fragment
fn fs_grass_simple(in: Varyings) -> @location(0) vec4<f32> {
    let tip = mix(material.color2.rgb, material.color.rgb, smoothstep(0.0, 0.95, in.uv.y));
    let flower = floor(in.uv.x + 0.0005);
    let bloom = flower == GRASS_PETAL || flower == GRASS_HEART;
    // Every blade is a little lighter or darker, and dark at its foot.
    let own = mix(0.82, 1.15, fract(in.uv.x)) * mix(0.6, 1.0, in.uv.y);
    let base = select(tip * own, max(material.emissive.rgb, vec3<f32>(0.2)), bloom) * in.color.rgb;
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let lit = max(globals.sun_direction.y, 0.0) * shadow(in.world, up);
    let light = simple_light(base, in.world, up, lit) + simple_lamps(base, up, in.world);
    return vec4<f32>(simple_fog(light, in.world), 1.0);
}

@fragment
fn fs_water_simple(in: Varyings) -> @location(0) vec4<f32> {
    let v = normalize(globals.camera.xyz - in.world);
    let flat_view = pow(1.0 - abs(v.y), 3.0);
    let base = mix(mix(material.color2.rgb, material.color.rgb, 0.4),
        globals.sky.rgb * 0.5 + globals.horizon.rgb * 0.5, flat_view * 0.7);
    return vec4<f32>(simple_fog(base, in.world), 0.9);
}

@fragment
fn fs_sky_simple(in: SkyVaryings) -> @location(0) vec4<f32> {
    let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - globals.camera.xyz);
    let color = mix(globals.horizon.rgb, globals.sky.rgb, clamp(direction.y * 2.0, 0.0, 1.0));
    return vec4<f32>(encode_target(store_light(color)), 1.0);
}
