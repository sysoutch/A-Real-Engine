// How light falls on a surface: sun, lamps, the sky, and light that bounces off other
// things.

// How open the place behind a pixel is: 1 in the open, less in corners and
// next to things. Worked out once for the whole picture, see fs_occlusion.
fn openness_at(pixel: vec2<f32>) -> f32 {
    let strength = globals.occlusion.x * globals.occlusion.w;
    if strength <= 0.0 {
        return 1.0;
    }
    let size = vec2<f32>(textureDimensions(occlusion_map));
    let open = textureSampleLevel(occlusion_map, trail_sampler, pixel / size, 0.0).r;
    // Squared, so that half hidden places are clearly darker than open ones.
    return 1.0 - strength * (1.0 - open * open);
}

// The bright net that waves throw on the ground below them.
fn light_pattern(world: vec3<f32>) -> f32 {
    if !HAS_WATER {
        return 0.0;
    }
    let below = globals.water.x - world.y;
    let area = globals.water_area;
    let inside = world.x > area.x && world.z > area.y && world.x < area.z && world.z < area.w;
    if globals.water.w < 0.5 || below <= 0.0 || !inside || low_poly() || globals.detail.x < 1.5 {
        return 0.0;
    }
    let t = globals.camera.w;
    // Follows the sunlight down, so that it does not slide over slopes.
    let p = world.xz + globals.sun_direction.xz / max(globals.sun_direction.y, 0.2) * below;
    let bend = vec2<f32>(fbm(p * 0.9 + t * 0.21), fbm(p * 0.9 - t * 0.17 + 7.0)) * 0.7;
    let a = 1.0 - smoothstep(0.0, 0.22, cracks(p * 1.15 + bend + vec2<f32>(t * 0.13, t * 0.07)));
    let b = 1.0 - smoothstep(0.0, 0.26, cracks(p * 0.85 - bend + vec2<f32>(-t * 0.09, t * 0.11) + 3.7));
    let net = a * b * 3.0 + min(a, b) * 0.8;
    // None right at the surface, and less the deeper it is.
    return net * smoothstep(0.0, 0.35, below) * exp(-below * 0.22) * globals.water.z;
}

// Where a place lies in the grid of bounced light, from 0 to 1, and how much that
// counts there: it fades out at the border of the grid.
fn bounce_place(world: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if !HAS_BOUNCE {
        return vec4<f32>(0.0);
    }
    if globals.bounce_low.w <= 0.0 {
        return vec4<f32>(0.0);
    }
    let out = globals.bounce_size.w;
    let here = (world - globals.bounce_low.xyz) * globals.bounce_size.xyz;
    let place = here + n * out * globals.bounce_size.xyz;
    let inside = min(here, 1.0 - here) / (globals.bounce_size.xyz * max(out, 0.001));
    let there = smoothstep(-1.0, 0.0, min(inside.x, min(inside.y, inside.z)));
    return vec4<f32>(clamp(place, vec3<f32>(0.0), vec3<f32>(1.0)), there);
}

// The light there on what faces this way, and in alpha how much sky that sees.
fn bounce_light(place: vec3<f32>, way: vec3<f32>) -> vec4<f32> {
    let size = vec3<f32>(textureDimensions(bounce_map));
    let count = vec3<f32>(size.x, size.y / 6.0, size.z);
    let at = (place * (count - 1.0) + 0.5) / size;
    let side = select(vec3<f32>(0.0, 2.0, 4.0), vec3<f32>(1.0, 3.0, 5.0), way < vec3<f32>(0.0)) / 6.0;
    let share = way * way;
    let light = textureSampleLevel(bounce_map, trail_sampler, at + vec3<f32>(0.0, side.x, 0.0), 0.0) * share.x
        + textureSampleLevel(bounce_map, trail_sampler, at + vec3<f32>(0.0, side.y, 0.0), 0.0) * share.y
        + textureSampleLevel(bounce_map, trail_sampler, at + vec3<f32>(0.0, side.z, 0.0), 0.0) * share.z;
    return vec4<f32>(light.rgb * globals.bounce_low.w, light.a);
}

// Light from everywhere on what faces this way.
fn light_around(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let far = mix(globals.light_below.rgb, globals.light_above.rgb, n.y * 0.5 + 0.5);
    let place = bounce_place(world, n);
    if place.w <= 0.0 {
        return far;
    }
    return mix(far, bounce_light(place.xyz, n).rgb, place.w);
}

fn light_term(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness: f32,
) -> vec3<f32> {
    let h = normalize(v + l);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.001);
    let nh = max(dot(n, h), 0.0);
    let a = roughness * roughness;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    // Dims the sun on very smooth things. Pages for three.js want all of it.
    let dimmed = select(0.00001, 0.0000000001, globals.fog.w > 0.5);
    let distribution = a2 / (3.14159 * d * d + dimmed);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let visibility = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    let diffuse = (1.0 - fresnel) * (1.0 - metallic) * base / 3.14159;
    return (diffuse + distribution * visibility * fresnel) * nl;
}

// How much of the ambient occlusion also dims lamps and the sun.
const DIRECT_SHADE: f32 = 0.45;

// How much sun a place gets that lies between bumps of its own surface.
var<private> bump_sun: f32 = 1.0;

// How much of the sky a place sees. Lamps shine there all the same.
var<private> sky_share: f32 = 1.0;

// How much of the surroundings a surface mirrors, as three.js reckons it. Rough
// things hardly get brighter towards their rim.
fn mirrored_share(f0: vec3<f32>, nv: f32, roughness: f32) -> vec3<f32> {
    let r = roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let parts = vec2<f32>(-1.04, 1.04) * a + r.zw;
    return f0 * parts.x + parts.y;
}

// Three colors that stand for all of the surroundings.
fn own_surroundings(direction: vec3<f32>) -> vec3<f32> {
    let far = select(globals.mirrored[2].rgb, globals.mirrored[0].rgb, direction.y > 0.0);
    return mix(globals.mirrored[1].rgb, far, smoothstep(0.0, 0.7, abs(direction.y)));
}

// One of the parts of the image that `mirror.rs` makes: the sharp one, or one of five that are
// blurred for a step of roughness.
fn own_part(across: f32, down: f32, part: f32) -> vec3<f32> {
    let high = select(64.0, 128.0, part < 0.5);
    let first = select(64.0 + 64.0 * part, 0.0, part < 0.5);
    let row = first + clamp(down * high, 0.5, high - 0.5);
    let y = textureSampleLevel(sky_map, sky_sampler, vec2<f32>(across, row / 448.0), 0.0).rgb;
    return y / max(vec3<f32>(1.0) - y, vec3<f32>(0.01));
}

// Where a direction is in such a part.
fn own_place(direction: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(
        atan2(direction.x, -direction.z) / 6.2831853 + 0.5,
        acos(clamp(direction.y, -1.0, 1.0)) / 3.1415927,
    );
}

// The surroundings that a page for three.js gives, as a surface of this roughness mirrors them.
fn own_picture(direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    let place = own_place(direction);
    let step = roughness * 5.0;
    let part = min(floor(step), 4.0);
    return mix(own_part(place.x, place.y, part), own_part(place.x, place.y, part + 1.0), step - part) * globals.mirrored[1].w;
}

fn shade(
    world: vec3<f32>, n: vec3<f32>, geometric: vec3<f32>,
    base: vec3<f32>, metallic: f32, roughness_in: f32, openness: f32,
) -> vec3<f32> {
    let roughness = clamp(roughness_in, 0.045, 1.0);
    let v = normalize(globals.camera.xyz - world);
    var color = vec3<f32>(0.0);
    // Sides that turn away from the sun need no shadow.
    if dot(n, globals.sun_direction.xyz) > 0.0 {
        color = light_term(n, v, globals.sun_direction.xyz, base, metallic, roughness)
            * globals.sun_color.rgb * shadow_on(world, geometric) * bump_sun * (1.0 + light_pattern(world));
    }

    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let light = lamps.each[i];
        let offset = light.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.01);
        let ratio = distance2 / (light.position_range.w * light.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        color += light_term(n, v, normalize(offset), base, metallic, roughness)
            * light.color.rgb * window * window * lamp_cone(light, offset) / distance2;
    }

    // Corners also get a little less direct light. That is not how light
    // works, but without it shade only shows where the sun does not reach.
    color *= mix(1.0, openness, DIRECT_SHADE);

    // Light from the sky above and the ground below.
    let bounce = bounce_place(world, n);
    var irradiance = mix(globals.light_below.rgb, globals.light_above.rgb, n.y * 0.5 + 0.5);
    if MIRRORS_PICTURE && globals.mirrored[1].w > 0.0 {
        // The roughest part is the light that falls onto a side. It takes the place of the
        // two colors that stand for it elsewhere.
        let place = own_place(n);
        irradiance += own_part(place.x, place.y, 5.0) * globals.mirrored[1].w
            - mix(globals.mirrored[2].rgb, globals.mirrored[0].rgb, n.y * 0.5 + 0.5);
    }
    if bounce.w > 0.0 {
        irradiance = mix(irradiance, bounce_light(bounce.xyz, n).rgb, bounce.w);
    }
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let nv = max(dot(n, v), 0.0);
    var fresnel = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(1.0 - nv, 5.0);
    let mirrored = reflect(-v, n);
    let has_own = globals.mirrored[0].w > 0.5;
    var reflected = vec3<f32>(0.0);
    if has_own {
        fresnel = mirrored_share(f0, nv, roughness);
        reflected = own_surroundings(mirrored);
        if MIRRORS_PICTURE && globals.mirrored[2].w > 0.0 {
            reflected = mix(open_sky(mirrored) * globals.mirrored[2].w, reflected, smoothstep(0.1, 0.6, roughness));
        }
    } else {
        reflected = open_sky(mirrored);
    }
    // Nobody sees clouds in rough things, and they cost more than all of the
    // light. The fewer looks into the clouds, the smoother it has to be.
    let clouded = 1.0 - smoothstep(0.6, 0.8, roughness + select(0.0, 0.3, globals.sky_more.z < 4.0));
    if !IS_MATT && clouded > 0.0 {
        let above = clouds(mirrored, 1.0, roughness);
        reflected = mix(reflected, above.rgb, above.a * clouded);
    }
    // Light that is set by hand has nothing in it to be mirrored.
    var around = irradiance * select(1.0, globals.counts.y, globals.fog.w > 0.5);
    if has_own {
        // Blurred so much that only up and down are left.
        around = mix(globals.mirrored[2].rgb, globals.mirrored[0].rgb, mirrored.y * 0.5 + 0.5);
    }
    reflected *= globals.counts.y;
    if bounce.w > 0.0 {
        // Indoors, the sky is only mirrored where it can be seen.
        let toward = bounce_light(bounce.xyz, mirrored);
        around = mix(around, toward.rgb, bounce.w);
        let seen = smoothstep(0.35, 0.9, toward.a);
        reflected = mix(reflected, mix(toward.rgb, reflected, seen), bounce.w);
    }
    if MIRRORS_PICTURE && has_own && globals.mirrored[1].w > 0.0 {
        // Rough things mirror rather what is above them than what is beside.
        let toward = normalize(mix(mirrored, n, pow(roughness, 4.0)));
        reflected = own_picture(toward, roughness) * globals.counts.y;
    } else {
        reflected = mix(reflected, around, roughness);
    }
    color += (irradiance * base * (1.0 - metallic) + reflected * fresnel) * openness * sky_share;
    return color;
}
