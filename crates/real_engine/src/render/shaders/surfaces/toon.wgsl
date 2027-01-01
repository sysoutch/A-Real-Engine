// Cartoon materials with steps of light, patterns and outlines.

// The full light on a flat side, the same all around a thing.
fn toon_light() -> vec3<f32> {
    let around = globals.sky.rgb * 0.4 + globals.horizon.rgb * 0.45;
    let own = (globals.light_above.rgb + globals.light_below.rgb) * 0.5;
    return globals.sun_color.rgb * 0.37 + select(around * globals.counts.y, own, globals.fog.w > 0.5);
}

// Turns a smooth change from 0 to 1 into steps. `middle` is where the middle
// one lies.
fn toon_steps(x: f32, middle: f32) -> f32 {
    let edges = clamp(i32(material.params.x + 0.5) - 1, 1, 5);
    let gap = 0.42 / f32(edges);
    // One pixel wide at least, so that crisp steps have smooth stairs.
    let soft = max(fwidth(x) * 0.7, material.params.y * mix(0.4, gap * 0.5, f32(edges - 1) / 4.0));
    var sum = 0.0;
    for (var k = 0; k < edges; k++) {
        let edge = middle + (f32(k) - f32(edges - 1) * 0.5) * gap;
        sum += smoothstep(edge - soft, edge + soft, x);
    }
    return sum / f32(edges);
}

// How much of the shade's pattern covers a pixel, for a shade from 0 to 1. It
// stays the same size on the screen and follows the thing.
fn toon_pattern(world: vec3<f32>, origin: vec3<f32>, shade: f32) -> f32 {
    let here = globals.view_proj * vec4<f32>(world, 1.0);
    let place = here.xy / here.w;
    let pixel = vec2<f32>(dpdx(place.x), dpdy(place.y));
    let foot = globals.view_proj * vec4<f32>(origin, 1.0);
    let from_foot = select(place, place - foot.xy / max(foot.w, 0.01), foot.w > 0.01);
    // In pixels of a picture that is 1080 high.
    let fine = 540.0 * abs(pixel.y);
    let p = from_foot / select(vec2<f32>(1.0), pixel, abs(pixel) > vec2<f32>(1e-9)) * fine;
    let cell = 11.0 * max(material.extra.z, 0.2);
    let q = vec2<f32>(p.x + p.y, p.y - p.x) * 0.70711 / cell;
    let blur = 0.75 * fine / cell;
    if material.extra.y < 1.5 {
        let away = length(fract(q) - 0.5);
        let reach = sqrt(shade) * 0.74;
        return smoothstep(reach + blur, reach - blur, away) * step(0.02, shade);
    }
    let lines = abs(fract(q) - 0.5);
    let crossed = material.extra.y > 2.5;
    let first = select(shade, min(shade * 1.4, 1.0) * 0.6, crossed) * 0.5;
    var ink = smoothstep(first + blur, first - blur, lines.x) * step(0.02, shade);
    if crossed {
        let second = max(shade - 0.45, 0.0) * 0.6;
        ink = max(ink, smoothstep(second + blur, second - blur, lines.y) * step(0.02, second));
    }
    return ink;
}

fn toon_surface(in: Varyings, front: bool) -> LitSurface {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let geometric = select(smooth_n, facet(in.world, smooth_n), low_poly());
    let base = textureSample(color_texture, color_sampler, in.uv) * material.color * in.color;
    let bump = read_bump(textureSample(normal_texture, color_sampler, in.uv).xyz);
    let glow = textureSample(emissive_texture, color_sampler, in.uv).rgb * material.emissive.rgb;
    let bent = bend_normal(geometric, in.world, in.spot, vec3<f32>(bump.xy * material.bumps.xy, max(bump.z, 0.01)));
    let n = select(bent, geometric, low_poly());
    return LitSurface(base, n, geometric, 0.0, 1.0, 1.0, glow, 0.0);
}

@fragment
fn fs_toon(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return toon_picture(in, front, toon_surface(in, front));
}

fn lamp_most(lamp: PointLight) -> f32 {
    return max(max(lamp.color.r, lamp.color.g), max(lamp.color.b, 0.001));
}

// How bright a lamp is at a place that lies this far from it, 0 to 4.
fn toon_level(lamp: PointLight, offset: vec3<f32>) -> f32 {
    let distance2 = max(dot(offset, offset), 0.01);
    let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
    let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
    let bright = lamp_most(lamp) * window * window * lamp_cone(lamp, offset) / distance2 * 0.31;
    return bright / (bright + 0.6) * 4.0;
}

// Lights a surface like a drawing.
fn toon_picture(in: Varyings, front: bool, s: LitSurface) -> vec4<f32> {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let base = s.base;
    let n = s.n;
    let v = normalize(globals.camera.xyz - in.world);
    let l = globals.sun_direction.xyz;

    // From 0 for sides that turn away from the sun to 1 for those that face it.
    let facing = dot(n, l) * 0.5 + 0.5;
    // Shadows of other things, as dark as asked for, with an edge as crisp as
    // that of the thing's own shade.
    let strength = globals.sun_direction.w * globals.shadows.z;
    let open = 1.0 - (1.0 - shadow_on(in.world + l * 0.08, s.geometric)) / max(strength, 0.001);
    let fuzzy = max(fwidth(open) * 0.7, 0.06 + 0.44 * material.params.y);
    // Sides that turn away have their own steps. The shadow that a thing throws
    // on itself there would fray them.
    let turned_to = smoothstep(-0.10, 0.03, dot(smooth_n, l));
    let sunny = mix(1.0, smoothstep(0.5 - fuzzy, 0.5 + fuzzy, open), strength * turned_to);

    let middle = clamp(material.extra.x, 0.0, 1.0);
    var lit = toon_steps(facing, middle) * sunny;
    if material.extra.y > 0.5 {
        let own = smoothstep(middle + 0.22, middle - 0.36, facing);
        lit = 1.0 - toon_pattern(in.world, in.origin, max(own, (1.0 - sunny) * 0.62));
    }
    let light = toon_light();
    let tint = material.color2.rgb;
    var color = base.rgb * mix(tint, vec3<f32>(1.0), lit) * light;
    // Corners get a hint of the shade's color.
    color *= mix(mix(vec3<f32>(1.0), tint, 0.45), vec3<f32>(1.0), s.shading * openness_at(in.clip.xy));

    // Lamps throw pools of light with steps of their own.
    let across = dpdx(in.world);
    let down = dpdy(in.world);
    var near = lamps_near(in.world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let lamp = lamps.each[i];
        let offset = lamp.position_range.xyz - in.world;
        let turned = smoothstep(-0.02, 0.04 + material.params.y * 0.6, dot(n, normalize(offset)));
        // Three steps, wherever the lamp is as bright as they are.
        let level = toon_level(lamp, offset);
        // How much it changes to the next pixel. Browsers do not allow fwidth
        // here, as neighbours can look at other lamps.
        let change = abs(toon_level(lamp, offset - across) - level)
            + abs(toon_level(lamp, offset - down) - level);
        let blur = clamp(max(change, material.params.y), 0.02, 1.0);
        let stepped = floor(level) + smoothstep(1.0 - blur, 1.0, fract(level));
        let share = min(stepped / 4.0, 0.85);
        color += base.rgb * lamp.color.rgb / lamp_most(lamp) * turned * 0.6 * share / (1.0 - share);
    }

    // The highlight is a patch with an edge.
    let size = material.params.z;
    if size > 0.0 {
        let shine = dot(n, normalize(v + l));
        let limit = 1.0 - size * size * 0.12;
        let blur = max(fwidth(shine) * 0.7, material.params.y * 0.03);
        let amount = smoothstep(limit - blur, limit + blur, shine) * sunny * step(0.0, dot(n, l));
        color = mix(color, mix(base.rgb, vec3<f32>(1.0), 0.8) * light * 1.25, amount * 0.85);
    }
    // So is the light around the rim, mostly on the side of the sun.
    let rim = material.params.w;
    if rim > 0.0 {
        let grazing = 1.0 - max(dot(n, v), 0.0);
        let limit = 1.0 - rim * 0.55 * smoothstep(0.15, 0.85, facing);
        let blur = max(fwidth(grazing) * 0.7, 0.01 + material.params.y * 0.2);
        let amount = smoothstep(limit - blur, limit + blur, grazing) * mix(0.35, 1.0, sunny);
        color += mix(base.rgb, vec3<f32>(1.0), 0.35) * light * amount * 0.45;
    }

    var alpha = select(1.0, base.a, material.options.z > 0.5);
    if material.options.x > 0.0 {
        alpha = clamp((base.a - material.options.x) / max(fwidth(base.a), 0.0001) + 0.5, 0.0, 1.0);
        if alpha <= 0.0 {
            discard;
        }
    }
    if material.slant.z > 0.5 {
        alpha *= cut_share(in.world);
        if alpha <= 0.0 {
            discard;
        }
    }
    return vec4<f32>(finish(color + s.glow, in.world), alpha);
}

struct OutlineVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

// The far side of the thing, moved out until it shows around the near side.
fn outline_varyings(v: VertexIn, m: mat4x4<f32>) -> OutlineVaryings {
    var out: OutlineVaryings;
    var world = (m * vec4<f32>(v.position, 1.0)).xyz;
    let away = (globals.view_proj * vec4<f32>(world, 1.0)).w;
    // How large something one meter high is at a distance of one meter.
    let zoom = length(vec3<f32>(
        globals.view_proj[0].y, globals.view_proj[1].y, globals.view_proj[2].y));
    // Thinner far away, or small things would be all line.
    let width = material.outline.w * min(1.0, 14.0 / max(away, 0.001));
    world += world_normal(m, unfold(v.normal)) * v.uv.x * width * max(away, 0.0) / (540.0 * zoom);
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    return out;
}

@vertex
fn vs_outline(v: VertexIn, i: InstanceIn) -> OutlineVaryings {
    return outline_varyings(v, model_matrix(i));
}

@vertex
fn vs_outline_skinned(v: VertexIn, i: InstanceIn, b: BonesIn) -> OutlineVaryings {
    return outline_varyings(v, skin_matrix(i, b));
}

@fragment
fn fs_outline(in: OutlineVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(finish(material.outline.rgb * toon_light(), in.world), 1.0);
}
