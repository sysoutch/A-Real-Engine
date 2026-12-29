// The sky: its colors, clouds, stars, moon and northern lights, and the pass that draws
// it.

// The picture of the sky. It was made for the screen, so what film does to it
// at the end is taken back here.
fn sky_picture(direction: vec3<f32>) -> vec3<f32> {
    let around = atan2(direction.x, -direction.z) / 6.2831853 + 0.5 + globals.sky_image.x;
    let down = acos(clamp(direction.y, -1.0, 1.0)) / 3.1415927;
    let y = textureSampleLevel(sky_map, sky_sampler, vec2<f32>(around, down), 0.0).rgb;
    return light_behind(y) * globals.sky_more.w;
}

// The sky without clouds.
fn open_sky(direction: vec3<f32>) -> vec3<f32> {
    if globals.sky_more.w > 0.0 {
        return sky_picture(direction);
    }
    let up = clamp(direction.y, 0.0, 1.0);
    var color = mix(globals.horizon.rgb, globals.sky.rgb, pow(up, 0.55));
    let to_sun = globals.sun_direction.xyz;
    let sun = max(dot(direction, to_sun), 0.0);
    if globals.sky_glow.a > 0.0 {
        let flat = normalize(vec2<f32>(direction.x, direction.z) + 0.00001);
        let side = dot(flat, normalize(to_sun.xz + 0.00001)) * 0.5 + 0.5;
        let low = exp(-up * 5.0);
        color = mix(color, globals.sky_glow.rgb * 1.6, clamp(globals.sky_glow.a * low * side * side * side * 0.8, 0.0, 1.0));
        color += globals.sky_glow.rgb * globals.sky_glow.a * pow(sun, 8.0) * 0.35;
    }
    let size = globals.sky_more.x;
    if size > 0.0 {
        let halo = pow(sun, 24.0) * 0.05;
        let disc = pow(sun, 900.0 / (size * size)) * 2.0;
        color += globals.sun_color.rgb * (halo + select(disc, 0.0, globals.sky_more.y > 0.5));
    }
    return color;
}

// Folded noise, or what is left of it when it is blurred: nothing but its middle.
fn cloud_heaps(p: vec2<f32>, blur: f32) -> f32 {
    if blur >= 1.0 {
        return 0.3;
    }
    return mix(abs(noise(p) * 2.0 - 1.0), 0.3, blur);
}

// `blur` is how wide the image is spread, as the clouds count: 0 is sharp.
fn cloud_shape(p: vec2<f32>, blur: f32) -> f32 {
    let bend = vec2<f32>(noise(p * 0.7 + 5.0), noise(p * 0.7 + 71.0)) * 0.9;
    let q = p + bend;
    // Heaps: the finer noises are folded, which makes round edges.
    let heaps = cloud_heaps(q * 2.9 + 17.0, blur * 2.9) * 0.17 + cloud_heaps(q * 6.7 + 41.0, blur * 6.7) * 0.10
        + cloud_heaps(q * 14.9 + 83.0, blur * 14.9) * 0.055 + cloud_heaps(q * 31.0 + 7.0, blur * 31.0) * 0.03;
    return noise(q) * 0.72 + 0.27 - heaps;
}

// Clouds in a direction: their color, and how much of the sky they hide. They
// float in a flat layer that is looked into `looks` times on the way up.
// Rough surfaces see them blurred.
fn clouds(direction: vec3<f32>, looks: f32, roughness: f32) -> vec4<f32> {
    if !HAS_CLOUDS {
        return vec4<f32>(0.0);
    }
    let cover = globals.sky_clouds.x;
    if cover <= 0.0 || direction.y <= 0.0 {
        return vec4<f32>(0.0);
    }
    // The same angle covers more of them, the lower one looks.
    let low = max(direction.y, 0.0) + 0.16;
    let blur = roughness * roughness * 1.6 * globals.sky_clouds.z / (low * low);
    let soft = mix(0.05, 0.3, globals.sky_clouds.y) + min(blur, 1.0) * 0.6;
    // Bent like the sky, or clouds at the horizon would shrink to nothing.
    let flat = direction.xz / (direction.y + 0.16) * 2.6 * globals.sky_clouds.z;
    let wind = vec2<f32>(0.021, 0.009) * globals.camera.w * globals.sky_clouds.w * globals.sky_clouds.z + 40.0;
    let limit = mix(0.86, 0.14, cover);
    let to_sun = globals.sun_direction.xyz;
    let aside = to_sun.xz / max(length(to_sun), 0.001) * 0.32;
    var color = vec3<f32>(0.0);
    var open = 1.0;
    for (var i = 0.0; i < looks; i += 1.0) {
        let h = (i + 0.5) / looks;
        let p = flat * (1.0 + h * 0.07) + wind;
        // Flat below and round on top.
        // The blur also reaches out past their edges.
        let shape = cloud_shape(p, blur) - limit - h * h * 0.16 + min(blur, 1.0) * 0.25;
        if shape <= 0.0 {
            continue;
        }
        let there = smoothstep(0.0, soft, shape);
        // Less cloud on the way to the sun lets more light through.
        let toward = noise(p + aside + 0.35) * 0.6 + noise((p + aside) * 2.3 + 17.0) * 0.4;
        let light = clamp(1.12 - shape * 1.9 + h * 0.25 - (toward - 0.5) * 1.3, 0.0, 1.0);
        let here = mix(globals.sky_shade.rgb, globals.sky_light.rgb, light);
        let hides = 1.0 - pow(1.0 - there * 0.96, 3.0 / looks);
        color += here * hides * open;
        open *= 1.0 - hides;
    }
    var hidden = 1.0 - open;
    if hidden <= 0.001 {
        return vec4<f32>(0.0);
    }
    color /= hidden;
    // The sun shines through thin edges.
    let sun = max(dot(direction, to_sun), 0.0);
    color += globals.sun_color.rgb * pow(sun, 12.0) * (1.0 - hidden) * 0.35;
    // Far away they fade into the haze.
    let haze = exp(-direction.y * 9.0);
    color = mix(color, open_sky(direction), haze * 0.75);
    return vec4<f32>(color, hidden * smoothstep(0.0, 0.07, direction.y));
}

// The sky as it lights things and shows in water and on shiny surfaces.
fn sky_color(direction: vec3<f32>) -> vec3<f32> {
    let color = open_sky(direction);
    let above = clouds(direction, 1.0, 0.0);
    return mix(color, above.rgb, above.a);
}

fn stars(direction: vec3<f32>) -> vec3<f32> {
    // The upper half of the sky, folded open into a square.
    let flat = direction.xz / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let grid = vec2<f32>(flat.x + flat.y, flat.x - flat.y) * 90.0;
    var color = vec3<f32>(0.0);
    for (var layer = 0.0; layer < 2.0; layer += 1.0) {
        let p = grid * (1.0 + layer * 0.83) + layer * 31.7;
        let cell = floor(p);
        let place = vec2<f32>(hash2(cell + 11.0), hash2(cell + 47.0)) * 0.7 + 0.15;
        let rank = hash2(cell + 93.0);
        let bright = pow(rank, 60.0) * 4.0 + pow(rank, 12.0) * 0.45 + pow(rank, 3.0) * 0.05;
        let far = length(p - cell - place);
        let twinkle = 0.75 + 0.25 * sin(globals.camera.w * (1.0 + rank * 3.0) + rank * 80.0);
        let tint = mix(vec3<f32>(0.7, 0.82, 1.0), vec3<f32>(1.0, 0.86, 0.7), hash2(cell + 151.0));
        color += tint * bright * twinkle * smoothstep(0.09 + bright * 0.025, 0.0, far);
    }
    return color;
}

// The moon, with dark plains. The light hides what is behind it.
fn moon(direction: vec3<f32>, behind: vec3<f32>) -> vec3<f32> {
    let to_moon = globals.sun_direction.xyz;
    let side = normalize(cross(to_moon, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(to_moon.y) > 0.98)));
    let radius = 0.03 * globals.sky_more.x;
    let p = vec2<f32>(dot(direction, side), dot(direction, cross(side, to_moon))) / radius;
    let far = length(p);
    if dot(direction, to_moon) < 0.0 || far > 4.0 {
        return behind;
    }
    let plains = smoothstep(0.42, 0.66, fbm(p * 1.6 + 21.0)) * 0.42;
    let face = vec3<f32>(0.92, 0.95, 1.0) * (1.05 - plains) * (1.0 - 0.25 * far * far);
    let glow = vec3<f32>(0.35, 0.45, 0.65) * exp(-max(far - 1.0, 0.0) * 1.6) * 0.28 * smoothstep(4.0, 2.5, far);
    return mix(behind + glow, face, smoothstep(1.03, 0.97, far));
}

// Curtains of light, looked through from below.
fn northern_lights(direction: vec3<f32>, looks: f32) -> vec3<f32> {
    if direction.y < 0.03 {
        return vec3<f32>(0.0);
    }
    var color = vec3<f32>(0.0);
    let time = globals.camera.w;
    for (var i = 0.0; i < looks; i += 1.0) {
        let h = (i + random_cell(vec2<i32>(direction.xz * 9000.0)).x) / looks;
        let p = direction.xz / (direction.y + 0.12) * (0.9 + h * 0.55);
        let wave = p + vec2<f32>(noise(p * 0.9 + time * 0.03), noise(p * 0.9 + 60.0 - time * 0.02)) * 1.7;
        // A fold is a thin line in smooth noise.
        let fold = 1.0 - abs(noise(wave * vec2<f32>(0.55, 0.9) + 9.0) * 2.0 - 1.0);
        let rays = 0.55 + 0.45 * noise(vec2<f32>(wave.x * 7.0 + time * 0.15, wave.y * 2.0));
        let tone = mix(vec3<f32>(0.10, 1.0, 0.45), vec3<f32>(0.45, 0.18, 0.95), smoothstep(0.15, 0.95, h));
        color += tone * pow(fold, 9.0) * rays * exp(-h * 1.7);
    }
    let near = smoothstep(0.03, 0.25, direction.y);
    return color / looks * 2.4 * near;
}

// The sky as one sees it, with everything in it.
fn full_sky(direction: vec3<f32>) -> vec3<f32> {
    var color = open_sky(direction);
    if globals.sky_more.w <= 0.0 && direction.y > 0.0 {
        let clear = smoothstep(0.0, 0.3, direction.y);
        if globals.sky_light.a > 0.0 {
            color += stars(direction) * globals.sky_light.a * clear;
        }
        if globals.sky_shade.a > 0.0 {
            color += northern_lights(direction, globals.sky_more.z * 2.0) * globals.sky_shade.a;
        }
        if globals.sky_more.y > 0.5 && globals.sky_more.x > 0.0 {
            color = moon(direction, color);
        }
    }
    let above = clouds(direction, globals.sky_more.z, 0.0);
    return mix(color, above.rgb, above.a);
}

// ------------------------------------------------------------------------ sky

struct SkyVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyVaryings {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: SkyVaryings;
    out.clip = vec4<f32>(p, 1.0, 1.0);
    out.ndc = p;
    return out;
}

@fragment
fn fs_sky(in: SkyVaryings) -> @location(0) vec4<f32> {
    let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - globals.camera.xyz);
    if lens_depth(direction) > 0.0 {
        return vec4<f32>(finish(water_haze(direction), globals.camera.xyz + direction * 10000.0), 1.0);
    }
    // Passing the camera position means no fog.
    let color = finish(full_sky(direction), globals.camera.xyz);
    // A little noise, or dark skies would show steps from one tone to the next.
    let grain = random_cell(vec2<i32>(in.clip.xy)).x - 0.5;
    return vec4<f32>(color + grain / 255.0, 1.0);
}
