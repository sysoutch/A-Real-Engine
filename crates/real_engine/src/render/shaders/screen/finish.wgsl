// The last pass: puts the effects together, then the look, smooth edges and what being
// under water does.

// The look: bloom, exposure, temperature and saturation as light, then contrast, fade,
// vignette and grain as the eye sees them.
fn apply_look(stored: vec3<f32>, uv: vec2<f32>, ndc: vec2<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let encoded = globals.sky.a > 0.5;
    var light = stored;
    if encoded {
        light = to_light(stored);
    }
    let glow = textureSampleLevel(emissive_texture, color_sampler, uv, 0.0).rgb * globals.look_glow.x;
    if keeps_light() {
        // Exposure works on light, before film turns it into a picture.
        let exposure = globals.look.x * eye();
        light = clamp(film(stored_light(light) * exposure), vec3<f32>(0.0), vec3<f32>(1.0))
            + soft_glow(glow) * min(exposure, globals.look.x);
    } else {
        light = (light + glow) * globals.look.x;
    }
    let warmth = globals.look.w * 0.3;
    light *= vec3<f32>(1.0 + warmth, 1.0, 1.0 - warmth);
    let gray = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    light = max(mix(vec3<f32>(gray), light, globals.look.z), vec3<f32>(0.0));

    var seen = to_screen(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)));
    // More contrast bends the dark end instead of cutting it off, so that a
    // night keeps its shapes.
    let strength = globals.look.y;
    let straight = (seen - 0.5) * strength + 0.5;
    let bent = 0.5 * pow(max(seen * 2.0, vec3<f32>(0.0)), vec3<f32>(strength));
    seen = select(straight, bent, (seen < vec3<f32>(0.5)) & vec3<bool>(strength > 1.0));
    let fade = globals.look_glow.w;
    seen = seen * (1.0 - fade * 0.14) + fade * 0.07;
    seen *= 1.0 - globals.look_glow.z * smoothstep(0.3, 1.7, dot(ndc, ndc));
    let grain = fract(52.9829189 * fract(dot(pixel + fract(globals.camera.w) * 61.0, vec2<f32>(0.06711056, 0.00583715))));
    seen += (grain - 0.5) * globals.look_grain.x * 0.07;
    seen = clamp(seen, vec3<f32>(0.0), vec3<f32>(1.0));
    if encoded {
        return seen;
    }
    return to_light(seen);
}

// Brightness as the eye sees it, roughly.
fn brightness(color: vec3<f32>) -> f32 {
    let seen = dot(color, vec3<f32>(0.299, 0.587, 0.114));
    return select(sqrt(max(seen, 0.0)), seen, globals.sky.a > 0.5);
}

// Finds stairs along edges in the finished picture and blends along them.
// After "FXAA" by Timothy Lottes, in its short form.
fn smooth_edges(uv: vec2<f32>, here: vec3<f32>) -> vec3<f32> {
    let pixel = 1.0 / vec2<f32>(textureDimensions(color_texture));
    let nw = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(-0.5, -0.5) * pixel, 0.0).rgb);
    let ne = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(0.5, -0.5) * pixel, 0.0).rgb);
    let sw = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(-0.5, 0.5) * pixel, 0.0).rgb);
    let se = brightness(textureSampleLevel(color_texture, color_sampler, uv + vec2<f32>(0.5, 0.5) * pixel, 0.0).rgb);
    let middle = brightness(here);
    let least = min(middle, min(min(nw, ne), min(sw, se)));
    let most = max(middle, max(max(nw, ne), max(sw, se)));
    if most - least < max(0.03, most * 0.1) {
        return here;
    }
    var way = vec2<f32>(sw + se - nw - ne, nw + sw - ne - se);
    let soft = max((nw + ne + sw + se) * 0.03, 0.008);
    way = clamp(way / (min(abs(way.x), abs(way.y)) + soft), vec2<f32>(-8.0), vec2<f32>(8.0)) * pixel;
    let near = 0.5 * (textureSampleLevel(color_texture, color_sampler, uv - way / 6.0, 0.0).rgb
        + textureSampleLevel(color_texture, color_sampler, uv + way / 6.0, 0.0).rgb);
    let wide = near * 0.5 + 0.25 * (textureSampleLevel(color_texture, color_sampler, uv - way * 0.5, 0.0).rgb
        + textureSampleLevel(color_texture, color_sampler, uv + way * 0.5, 0.0).rgb);
    let found = brightness(wide);
    return select(wide, near, found < least || found > most);
}

@fragment
fn fs_finish(in: SkyVaryings) -> @location(0) vec4<f32> {
    let letters = globals.light_below.w > 0.5;
    var uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    var ndc = in.ndc;
    if globals.pixels.x > 0.5 {
        // Always the middle of one pixel, so nothing is mixed.
        let pixel = floor((in.clip.xy - globals.pixels.yz) / globals.pixels.x);
        uv = (pixel + 0.5) / vec2<f32>(textureDimensions(color_texture));
    }
    // Images can be clear where nothing is.
    let here = textureSampleLevel(color_texture, color_sampler, uv, 0.0);
    var color = here.rgb;
    var part: LetterPart;
    if letters {
        part = letter_part(uv, in.clip.xy);
        color = part.color;
        uv = part.middle;
        ndc = (uv - 0.5) * vec2<f32>(2.0, -2.0);
    } else if globals.look_grain.w > 0.5 && globals.pixels.x < 0.5 {
        color = smooth_edges(uv, color);
    }
    if !letters {
        color = through_lens(uv, color);
        color = with_air(uv, color);
    }
    if globals.counts.w > 0.5 {
        // Only the part of the glass that is below the waves, with a dark line
        // where the water clings to it.
        let far = globals.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
        let direction = normalize(far.xyz / far.w - globals.camera.xyz);
        let depth = lens_depth(direction);
        let wet = smoothstep(-0.002, 0.002, depth);
        color = mix(color, under_water_view(uv, ndc, direction), wet);
        color *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 0.006, abs(depth))) * f32(depth > -0.5);
    }
    if globals.look_grain.y > 0.5 {
        color = apply_look(color, uv, ndc, in.clip.xy);
    }
    if letters {
        color = letter_at(in.clip.xy, part, color);
    }
    return vec4<f32>(color, select(1.0, here.a, globals.sky_image.y > 0.5));
}

// What being below the surface does to the picture: it sways, the colors
// part a little at the edges, and light falls in from above.
fn under_water_view(uv: vec2<f32>, ndc: vec2<f32>, direction: vec3<f32>) -> vec3<f32> {
    let t = globals.camera.w;
    let sway = vec2<f32>(
        sin(uv.y * 17.0 + t * 1.7) + sin(uv.y * 41.0 - t * 2.3) * 0.4,
        cos(uv.x * 13.0 + t * 1.3) + cos(uv.x * 37.0 + t * 2.9) * 0.4) * 0.0032;
    let rim = dot(ndc, ndc);
    let split = ndc * rim * 0.004;
    let low = vec2<f32>(0.002);
    let high = vec2<f32>(0.998);
    var color = vec3<f32>(
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway + split, low, high), 0.0).r,
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway, low, high), 0.0).g,
        textureSampleLevel(color_texture, color_sampler, clamp(uv + sway - split, low, high), 0.0).b);

    // Beams that fan out from where the sun stands above the water.
    // Beams run parallel, so they also seem to meet on the far side, down on
    // the ground. There they are long gone: the light fades on its way.
    let sun = globals.sun_direction.xyz;
    let side = normalize(cross(sun, vec3<f32>(0.31, 0.17, 0.94)));
    let around = vec2<f32>(dot(direction, side), dot(direction, cross(sun, side)));
    let turn = around / max(length(around), 0.0001);
    let beams = smoothstep(0.52, 0.85,
        noise(turn * 7.0 + vec2<f32>(t * 0.25, 40.0)) * 0.6
        + noise(turn * 19.0 + vec2<f32>(80.0, -t * 0.35)) * 0.4);
    let from_sun = dot(direction, sun);
    let reach = smoothstep(-0.35, 0.75, from_sun) * smoothstep(-0.55, 0.15, direction.y)
        * smoothstep(0.0, 0.12, length(around)) * clamp(sun.y * 2.0, 0.0, 1.0);
    color += vec3<f32>(0.55, 0.85, 0.80) * beams * reach * 0.16;

    color *= mix(1.0, 0.7, smoothstep(0.35, 1.9, rim));
    return color;
}
