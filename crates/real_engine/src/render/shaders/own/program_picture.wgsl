// ------------------------ the picture of a program that a script brings

// The light on a surface. The place and the direction are as the camera sees
// them, because programs may move them.
fn page_light(
    towards: vec3<f32>, normal: vec3<f32>, base: vec4<f32>, metal: f32, rough: f32, glow: vec3<f32>,
) -> vec3<f32> {
    let world = page_turned_back(-towards) + globals.camera.xyz;
    var s: LitSurface;
    s.base = vec4<f32>(max(base.rgb, vec3<f32>(0.0)), clamp(base.a, 0.0, 1.0));
    s.n = normalize(page_turned_back(normal));
    s.geometric = normalize(page_in.normal) * select(-1.0, 1.0, page_front);
    // The program may show something else there than the shape, such as the top
    // of a liquid on the back of its glass.
    if dot(s.geometric, s.n) < 0.2 {
        s.geometric = s.n;
    }
    s.metallic = clamp(metal, 0.0, 1.0);
    s.roughness = clamp(rough, 0.0, 1.0);
    s.shading = 1.0;
    s.glow = glow;
    page_lit = s;
    page_lit_at = world;
    page_open = openness_at(page_in.clip.xy);
    return shade(world, s.n, s.geometric, s.base.rgb, s.metallic, s.roughness, page_open) + glow;
}

// Film, fog and reflections. Gives a color for the screen, before it is
// turned into its numbers.
fn page_finish(light: vec3<f32>) -> vec3<f32> {
    page_finished = true;
    if material.options.y > 0.5 {
        let fog = select(0.0, fog_share(page_in.world - globals.camera.xyz), globals.fog.x > 0.5);
        return mix(clamp(unlit_color(light), vec3<f32>(0.0), vec3<f32>(1.0)), globals.horizon.rgb, fog);
    }
    let stored = with_mirror_image(
        finish(max(light, vec3<f32>(0.0)), page_in.world), page_lit_at, page_lit, page_open);
    let full = stored_light(select(stored, to_light(stored), globals.sky.a > 0.5));
    let shown = clamp(film(full), vec3<f32>(0.0), vec3<f32>(1.0));
    page_above = max(full - light_behind(shown), vec3<f32>(0.0));
    return shown;
}

fn page_film(light: vec3<f32>) -> vec3<f32> {
    return clamp(film(max(light, vec3<f32>(0.0))), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn page_screen(light: vec3<f32>) -> vec3<f32> {
    return page_to_screen(light);
}

// What is behind a see-through surface, in the colors of the screen. Where that is
// not known, such as with low quality, it is the color of the horizon.
fn page_behind(uv: vec2<f32>) -> vec4<f32> {
    if globals.flat_counts.z < 0.5 || material.options.z < 0.5 {
        return vec4<f32>(page_screen(page_film(globals.horizon.rgb)), 1.0);
    }
    let seen = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    let stored = select(seen, to_light(seen), globals.sky.a > 0.5);
    return vec4<f32>(page_screen(page_film(stored_light(stored))), 1.0);
}

fn page_behind_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(scene_color));
}

fn page_result() -> vec4<f32> {
    let shown = to_light(clamp(page_pixel.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    let blends = material.options.z > 0.5;
    let alpha = select(1.0, clamp(page_pixel.a, 0.0, 1.0), blends);
    if material.options.y > 0.5 || !page_finished {
        let solid = material.options.x <= 0.0 && !blends && material.options.y > 0.5;
        return vec4<f32>(encode_target(shown), select(alpha, 0.0, solid && keeps_light()));
    }
    // What was too bright for the screen still is, unless it got darker.
    let light = light_behind(shown) + page_above * step(vec3<f32>(0.999), shown);
    return vec4<f32>(encode_target(store_light(light)), alpha);
}

@fragment
fn fs_own(in: PageVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    page_begin(in, front);
    return page_result();
}
