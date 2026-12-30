// The surface of the ground, put together from its look and its relief.

// For adding up what is seen from several sides.
fn ground_part(look: GroundLook, share: f32) -> GroundLook {
    return GroundLook(look.color * share, look.height * share, look.gloss * share,
        look.turf * share, look.tuft * share);
}

fn ground_sum(a: GroundLook, b: GroundLook) -> GroundLook {
    return GroundLook(a.color + b.color, a.height + b.height, a.gloss + b.gloss,
        a.turf + b.turf, a.tuft + b.tuft);
}

// What the light falls on.
struct GroundSurface {
    color: vec3<f32>,
    normal: vec3<f32>,
    // Without bumps.
    geometric: vec3<f32>,
    roughness: f32,
    open: f32,
    puddle: f32,
};

// Triangles in one color each.
fn plain_ground(turf: f32, turf_color: vec3<f32>,
    earth_color: vec3<f32>, has_image: bool, image_alpha: f32, border: GroundEdge) -> vec3<f32> {
    let has_road = ground_road() > 0.5 && image_alpha > 0.5;
    let road = select(earth_color, road_plain(ground_road()), has_road);
    // An image fades from one to the other. What is halfway goes to the
    // road, or triangles there would have a color of neither.
    let limit = select(0.5, 0.95, has_road && has_image);
    var base = mix(road, turf_color * 1.15, step(limit, turf));
    let kind = ground_border();
    if kind > 0.5 && image_alpha > 0.5 {
        let width = max(material.extra.z, 0.02);
        var band = road_plain(ROAD_COBBLES) * 1.3;
        if kind > EDGE_SNOW + 0.5 {
            band = road_plain(ROAD_ICE);
        } else if kind > EDGE_DIRT + 0.5 {
            band = road_plain(ROAD_SNOW);
        } else if kind > EDGE_GRASS + 0.5 {
            band = material.color2.rgb;
        } else if kind > EDGE_COBBLES + 0.5 {
            // An image has a mix of both colors there.
            band = select(turf_color * 0.8, base, has_image);
        }
        base = select(base, band, abs(border.far) < width * 0.5);
    }
    return base;
}

fn ground_surface(in: Varyings, front: bool) -> GroundSurface {
    let smooth_n = normalize(in.normal) * select(-1.0, 1.0, front);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let p = in.world.xz / max(material.params.x, 0.05);
    // Fine detail fades with distance, where it would only flicker.
    let near = 1.0 / (1.0 + distance(globals.camera.xyz, in.world) * 0.05);
    let broad = fbm(p * 0.33 + 3.0);

    // Where plants grow: taken from the color image, or spread in patches.
    let sampled = textureSample(color_texture, color_sampler, in.uv);
    let image = sampled.rgb;
    let image_alpha = sampled.a;
    let world_x = dpdx(in.world);
    let world_y = dpdy(in.world);
    // How the color image moves for each meter along X and Z.
    let flat_area = world_x.x * world_y.z - world_y.x * world_x.z;
    let turned = select(1.0 / flat_area, 0.0, abs(flat_area) < 1e-12);
    let across_x = dpdx(in.spot);
    let across_y = dpdy(in.spot);
    let uv_x = (across_x * world_y.z - across_y * world_x.z) * turned;
    let uv_z = (across_y * world_x.x - across_x * world_y.x) * turned;
    let seen = image * material.color.rgb;
    let has_image = ground_has_image();
    let turf = turf_at(seen, broad, in.spot, in.world.xz, meters_per_square(uv_x, uv_z));
    let turf_color = select(material.color.rgb, seen, has_image);
    let earth_color = select(material.color2.rgb, seen, has_image);
    let laid = select(1.0, smoothstep(0.0, 1.0, (image_alpha - 0.5) * 3.0 + fbm(p * 2.0)), has_image);
    var border: GroundEdge;
    border.far = 100.0;
    if ground_border() > 0.5 && laid > 0.01 {
        border = ground_edge(in.spot, in.world.xz, uv_x, uv_z, max(material.extra.z * 0.5, 0.06));
    }
    // There is one way through here for both looks, with loops that end early.
    // WebGL on Windows refuses a way out before or a branch around what compares
    // neighboring pixels, without a word about it.
    let plain = low_poly();
    var plain_color = vec3<f32>(0.0);
    if plain {
        plain_color = plain_ground(turf, turf_color, earth_color, has_image, image_alpha, border);
    }

    var g: GroundView;
    g.world = in.world.xz;
    g.top = in.world.xz;
    g.spot = in.spot;
    g.uv = in.uv;
    g.uv_x = uv_x;
    g.uv_z = uv_z;
    g.pixel_x = dpdx(in.uv);
    g.pixel_y = dpdy(in.uv);
    // As sharp as a line can be.
    g.footprint = max(length(world_x.xz), length(world_y.xz));
    g.border = border;
    pixel_wide = g.footprint;

    // Close by, bumps hide what is behind them and throw shadows.
    let rise = material.params.y * 0.035 * max(material.params.x, 0.05);
    let away = distance(globals.camera.xyz, in.world);
    let deep = (1.0 - smoothstep(globals.relief.z * 0.5, globals.relief.z, away))
        * smoothstep(0.5, 0.8, geometric.y) * globals.relief.w;
    // What lies here decides how deep to look, and flat roads need none of it.
    var here: GroundLook;
    here.turf = turf;
    var top = 0.0;
    // relief{ Left out for WebGL, see `without_relief` in shaders/mod.rs.
    if SHOWS_RELIEF && !plain && deep * rise > 0.0001 {
        top = relief_top(g, here);
    }
    // }relief
    let has_relief = SHOWS_RELIEF && top > 0.4;
    var hit: GroundHit;
    hit.at = in.world.xz;
    let e = max(g.footprint, 0.006);
    // relief{
    if has_relief {
        // At a flat angle the bumps get lower instead of the view going too
        // far, where it would meet stones that are somewhere else.
        let full = view_slide(view_direction(in.world), geometric, rise * deep);
        let lower = min(view_reach(turf, laid) / max(length(full) * top, 0.0001), 1.0);
        let slide = full * lower;
        let middle = in.world.xz - slide * (top * 0.5 - RELIEF_EVEN);
        find_near(g, middle, turf, laid);
        hit = ground_hit(in.world.xz, slide, top, geometric, rise * deep * lower, e);
    }
    // }relief

    // On steep slopes the pattern from above would be drawn out into long
    // streaks. There it is laid on from the sides, too. Most of the ground is
    // flat enough and only pays for a single side. The loop is there for
    // `ground_look` to stand in one place only: WebGL on Windows copies it into
    // every place that calls it, and took 25 instead of 8 seconds to start.
    var sides = pow(abs(geometric), vec3<f32>(6.0));
    sides = max(sides / (sides.x + sides.y + sides.z) - 0.03, vec3<f32>(0.0));
    sides /= sides.x + sides.y + sides.z;
    var look: GroundLook;
    var seen_height = 0.0;
    for (var side = 0; side < 3 && !plain; side++) {
        var share = sides.y;
        var at = hit.at;
        if side > 0 {
            let along_x = side == 1;
            share = select(sides.z, sides.x, along_x);
            if share <= 0.0 {
                continue;
            }
            g.world = select(in.world.xy, in.world.zy, along_x);
            let wide_x = select(world_x.xy, world_x.zy, along_x);
            let wide_y = select(world_y.xy, world_y.zy, along_x);
            g.footprint = max(length(wide_x), length(wide_y));
            pixel_wide = g.footprint;
            at = g.world;
        }
        let one = ground_look(g, at);
        if side == 0 {
            seen_height = one.height;
        }
        look = ground_sum(look, ground_part(one, share));
    }
    let base = look.color * in.color.rgb;
    let height = look.height;
    let edge = look.turf;
    let tuft_height = look.tuft;
    let gloss = look.gloss;

    var even = seen_height;
    if has_relief {
        even = hit.height;
    }
    // Grains that are too small to look around.
    let grain_x = clamp(dpdx(seen_height - even), -0.1, 0.1);
    let grain_y = clamp(dpdy(seen_height - even), -0.1, 0.1);

    // Bumps from the slope of the height, without needing it at more places.
    // After "Bump Mapping Unparametrized Surfaces on the GPU" by Morten Mikkelsen.
    let a = cross(world_y, geometric);
    let b = cross(geometric, world_x);
    let area = dot(world_x, a);
    // Bumps that were looked around jump from pixel to pixel. They are added
    // below, from their own slope.
    var from_above = 0.0;
    if has_relief {
        from_above = min(deep * 2.0, 1.0) * sides.y;
    }
    let calm = height - seen_height * from_above;
    var slope = (dpdx(calm) * a + dpdy(calm) * b) * sign(area);
    let strength = material.params.y * 0.035 * near * max(material.params.x, 0.05);
    if has_relief {
        // What is left of such jumps.
        slope *= min(0.6 * abs(area) / max(length(slope) * strength, 1e-9), 1.0);
    }
    var grains = (grain_x * a + grain_y * b) * sign(area) / max(abs(area), 1e-9);
    // Where the next pixel sees another bump, that is a jump and no grain.
    grains *= 1.0 - smoothstep(6.0, 14.0, length(grains));
    var n = normalize(abs(area) * geometric - slope * strength);
    if has_relief {
        // The neighbors of this pixel may see something else.
        var tilt = (vec3<f32>(hit.rises.x, 0.0, hit.rises.y) / e + grains) * rise * near;
        // The sides of stones are steeper than this pixel can show, and would
        // shine at their rim.
        tilt *= 1.0 / max(length(tilt) / 1.5, 1.0);
        n = normalize(n - tilt * from_above);
        bump_sun = mix(1.0, hit.sun, from_above);
    }

    let open = openness_at(in.clip.xy)
        * mix(1.0, mix(0.8, 1.0, tuft_height), edge * near);

    // Puddles gather in patches on level ground. Around them the ground is
    // damp: darker and a little shiny.
    let level = smoothstep(0.9, 0.985, geometric.y);
    let hollow = fbm(p * 0.42 + 21.0) + height * 0.06;
    let filled = material.extra.x * 0.72;
    let puddle = (1.0 - smoothstep(filled - 0.05, filled, hollow)) * level
        * step(0.0001, material.extra.x);
    let damp = (1.0 - smoothstep(filled, filled + 0.14, hollow)) * level
        * step(0.0001, material.extra.x);
    let wet_base = base * mix(1.0, 0.55, damp) * mix(1.0, 0.6, puddle);
    let t = globals.camera.w;
    let ripple = vec3<f32>(
        noise(p * 9.0 + vec2<f32>(t * 0.6, 0.0)) - 0.5, 0.0,
        noise(p * 9.0 + vec2<f32>(7.0, t * 0.5)) - 0.5) * 0.012;
    let wet_n = normalize(mix(n, geometric + ripple, puddle));
    let roughness = mix(mix(mix(0.9, 0.12, gloss), 0.5, damp * (1.0 - gloss)), 0.04, puddle);
    var it = GroundSurface(wet_base, wet_n, geometric, roughness, open, puddle);
    if plain {
        it = GroundSurface(plain_color * in.color.rgb, geometric, geometric, 0.95, it.open, 0.0);
    }
    return it;
}

@fragment
fn fs_ground(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let it = ground_surface(in, front);
    let color = shade(in.world, it.normal, it.geometric, it.color, 0.0, it.roughness, it.open);
    var shown = finish(color, in.world);
    if !IS_MATT && mirrors() && it.puddle > 0.0 {
        let v = normalize(globals.camera.xyz - in.world);
        let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(it.normal, v), 0.0), 5.0);
        let image = mirror_image(in.world, it.normal, 0.1);
        shown = mix(shown, image.rgb, clamp(fresnel + 0.3, 0.0, 1.0) * it.puddle * image.a);
    }
    return vec4<f32>(shown, 1.0);
}
