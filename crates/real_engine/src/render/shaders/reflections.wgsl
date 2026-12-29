// What surfaces mirror: the screen, the surroundings of the camera, or a true image of
// a flat mirror.

// How often a mirrored ray is looked at on its way over the screen, how often
// the place where it goes in is halved, and how many meters it is followed.
const MIRROR_STEPS: i32 = 44;
const MIRROR_HALVES: i32 = 9;
const MIRROR_REACH: f32 = 250.0;
// How deep things are taken to be behind what can be seen of them, in meters.
const MIRROR_THICK: f32 = 0.4;
// How far such images look past the rim, as a share of the screen for something
// one meter away.
const MIRROR_INWARDS: f32 = 0.25;
// Surfaces rougher than this mirror nothing.
const MIRROR_ROUGHEST: f32 = 0.45;

// Whether this step of the picture can show reflections. The first step draws
// what the others read, and has only an image of one pixel in its place.
fn mirrors() -> bool {
    if !HAS_MIRRORS {
        return false;
    }
    return globals.shadows.w > 0.5 && textureDimensions(scene_color).x > 1u;
}

// What a surface mirrors, found on the screen: follows the mirrored ray until
// it goes behind something in the scene depth, and takes the color there.
// Alpha is 0 when the ray leaves the screen or hits nothing, and the caller
// shows the sky instead. `blur` spreads the image, for surfaces that are not
// quite smooth. The color is finished, as the picture shows it.
fn screen_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    let from_camera = normalize(world - globals.camera.xyz);
    // Seen from under water the picture is too hazy for reflections.
    if lens_depth(from_camera) > 0.0 {
        return vec4<f32>(0.0);
    }
    let ray = reflect(from_camera, n);
    // Rays that come back towards the camera show things behind it.
    let visible = smoothstep(-0.1, 0.25, dot(ray, from_camera));
    if visible <= 0.0 {
        return vec4<f32>(0.0);
    }
    // The ray as a straight line on the screen, up to the edge of it. Even
    // steps there miss nothing that can be seen, however far away it is.
    let begin = globals.view_proj * vec4<f32>(world + n * 0.03, 1.0);
    let way = globals.view_proj * vec4<f32>(ray, 0.0);
    var reach = MIRROR_REACH;
    if way.w < 0.0 {
        reach = min(reach, (begin.w - 0.1) / -way.w);
    }
    if reach <= 0.0 {
        return vec4<f32>(0.0);
    }
    let end = begin + way * reach;
    let first = begin.xyz / begin.w;
    let line = end.xyz / end.w - first;
    let room = (sign(line.xy) - first.xy) / select(line.xy, vec2<f32>(0.00001), abs(line.xy) < vec2<f32>(0.00001));
    let longest = clamp(min(room.x, room.y), 0.0, 1.0);

    var count = 1;
    var halves = 0;
    var near = 0.0;
    var far = 0.0;
    var in_front = true;
    var hit = vec3<f32>(0.0, 0.0, -1.0);
    for (var k = 0; k < MIRROR_STEPS + MIRROR_HALVES * 2; k++) {
        // Closer together at the start, where things stand on the mirror.
        let part = f32(count) / f32(MIRROR_STEPS);
        let at = select(longest * part * sqrt(part), (near + far) * 0.5, halves > 0);
        let place = first + line * at;
        let uv = place.xy * vec2<f32>(0.5, -0.5) + 0.5;
        let there = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
        // Nothing is behind the sky.
        let behind = select(view_depth(place.z) - view_depth(there), -1.0, there >= 1.0);
        if halves > 0 {
            if behind > 0.0 {
                far = at;
                hit = vec3<f32>(uv, behind);
            } else {
                near = at;
            }
            halves -= 1;
            if halves > 0 {
                continue;
            }
            // Far behind means that the ray passed behind something, not into it.
            if hit.z < MIRROR_THICK * 2.0 {
                break;
            }
            hit.z = -1.0;
            near = far;
            in_front = false;
        } else if behind > 0.0 && in_front {
            far = at;
            hit = vec3<f32>(uv, behind);
            halves = MIRROR_HALVES;
            continue;
        } else {
            in_front = behind <= 0.0;
            near = at;
        }
        count += 1;
        if count > MIRROR_STEPS {
            break;
        }
    }
    if hit.z < 0.0 || halves > 0 {
        return vec4<f32>(0.0);
    }
    // Things have no back on the screen. Close behind their rim, the image goes
    // on for a bit instead of ending there.
    let solid = 1.0 - smoothstep(MIRROR_THICK, MIRROR_THICK * 2.0, hit.z);
    // How many meters away the thing is, for the blur.
    let travelled = distance(scene_place(hit.xy).world, world);
    // Such a ray stops at the very rim, where shiny things have the color of
    // the sky. What it would see is further in.
    let inwards = normalize(line.xy * vec2<f32>(0.5, -0.5) + 0.000001);
    let rim = scene_place(hit.xy).distance;
    let further = hit.xy + inwards * MIRROR_INWARDS / max(rim, 2.0) * smoothstep(0.02, 0.06, hit.z);
    let deeper = view_depth(textureSampleLevel(scene_depth, depth_sampler, further, 0.0).x);
    let same_thing = deeper < rim + 0.3;
    let uv = select(hit.xy, further, same_thing);
    // Images fade out towards the edge of the screen, where they would end.
    let edge = min(uv, 1.0 - uv);
    let inside = smoothstep(0.0, 0.07, edge.x) * smoothstep(0.0, 0.07, edge.y);
    let spread = blur * (0.004 + 0.02 * clamp(travelled * 0.1, 0.0, 1.0));
    var color = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    if spread > 0.0 {
        color = (color
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread, spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread * 0.6, spread), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(-spread, -spread * 0.6), 0.0).rgb
            + textureSampleLevel(scene_color, trail_sampler, uv + vec2<f32>(spread * 0.6, -spread), 0.0).rgb) / 5.0;
    }
    return vec4<f32>(color, inside * visible * solid);
}

// Half of the distances in the alpha of extra_map are nearer than this.
const AROUND_HALF: f32 = 8.0;

struct AroundPlace {
    uv: vec2<f32>,
    middle: vec3<f32>, // where it was seen from
    away: f32,
    there: f32,
};

// What the picture of the surroundings shows in one direction.
fn look_around(direction: vec3<f32>) -> AroundPlace {
    let a = abs(direction);
    var side = 0;
    var ahead = vec3<f32>(sign(direction.x), 0.0, 0.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if a.y >= a.x && a.y >= a.z {
        side = 4;
        ahead = vec3<f32>(0.0, sign(direction.y), 0.0);
        up = vec3<f32>(0.0, 0.0, 1.0);
    } else if a.z > a.x {
        side = 2;
        ahead = vec3<f32>(0.0, 0.0, sign(direction.z));
    }
    if ahead.x + ahead.y + ahead.z < 0.0 {
        side += 1;
    }
    let size = vec2<f32>(textureDimensions(extra_map));
    let pixels = globals.mirror[1].y * 0.5;
    let right = cross(ahead, up);
    // Each side has a rim of one pixel.
    let at = vec2<f32>(dot(direction, right), -dot(direction, up))
        / max(dot(direction, ahead), 0.0001) * (0.5 - 1.0 / pixels) + 0.5;
    let corner = vec2<f32>(f32(side % 3), f32(side / 3));
    var out: AroundPlace;
    out.uv = (corner + at) * pixels / size;
    // Not blended: between something and the sky there is nothing half as far.
    let pixel = clamp(vec2<i32>(out.uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
    let seen = textureLoad(extra_map, pixel, 0).a;
    out.middle = globals.around[side].xyz;
    out.there = globals.around[side].w;
    out.away = AROUND_HALF * seen / max(1.0 - seen, 0.001);
    return out;
}

// The color of a place in the picture of the surroundings, blended only with
// pixels that are not far behind it. Alpha fades out at the edges of things,
// which would have steps otherwise.
fn around_color(hit: AroundPlace) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(extra_map));
    let at = hit.uv * vec2<f32>(size) - 0.5;
    let part = fract(at);
    let limit = hit.away * 1.25 + 0.5;
    let farthest = limit / (limit + AROUND_HALF);
    var all = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let step = vec2<i32>(k & 1, k >> 1u);
        let pixel = clamp(vec2<i32>(floor(at)) + step, vec2<i32>(0), size - 1);
        let seen = textureLoad(extra_map, pixel, 0);
        let weights = mix(1.0 - part, part, vec2<f32>(step));
        let weight = weights.x * weights.y * select(0.0, 1.0, seen.a <= farthest);
        all += vec4<f32>(seen.rgb, 1.0) * weight;
    }
    return vec4<f32>(all.rgb / max(all.a, 0.0001), smoothstep(0.45, 0.95, all.a));
}

// How often a mirrored ray is compared with the surroundings, and how often the
// place where it meets something is halved.
const AROUND_STEPS: i32 = 28;
const AROUND_HALVES: i32 = 5;
// Things go on for so many meters behind what was seen of them, fading out.
const AROUND_THICK: f32 = 0.25;
// How far the roughest surface spreads the picture, as a share of one side.
const AROUND_SPREAD: f32 = 0.03;

// The same for rough surfaces, which see everything blurred.
fn around_blurred(hit: AroundPlace, blur: f32) -> vec4<f32> {
    let middle = around_color(hit);
    let spread = blur * AROUND_SPREAD * globals.mirror[1].y * 0.5;
    if spread < 0.7 {
        return middle;
    }
    let size = vec2<f32>(textureDimensions(extra_map));
    var all = vec4<f32>(middle.rgb, 1.0) * middle.a;
    var turn = vec2<f32>(0.92, 0.39);
    for (var k = 0; k < 6; k++) {
        var other = hit;
        other.uv += turn * spread * select(1.0, 0.5, (k & 1) == 0) / size;
        let seen = around_color(other);
        all += vec4<f32>(seen.rgb, 1.0) * seen.a;
        turn = vec2<f32>(turn.x * 0.5 - turn.y * 0.866, turn.x * 0.866 + turn.y * 0.5);
    }
    return vec4<f32>(all.rgb / max(all.a, 0.0001), all.a / 7.0);
}

// What a surface mirrors of the surroundings of the camera. Alpha is 0 where
// that is only sky. The surroundings were seen from the camera and not from the
// surface, so this follows the ray until it is behind something.
fn around_image(world: vec3<f32>, ray: vec3<f32>, blur: f32) -> vec4<f32> {
    // The first side is the first one that is drawn.
    if globals.around[0].w == 0.0 {
        return vec4<f32>(0.0);
    }
    let start = world - globals.camera.xyz;
    let near = max(length(start), 0.01);
    // Even steps of the angle under which the camera sees places on the ray.
    let whole = acos(clamp(dot(start / near, ray), -0.9999, 0.9999));
    var middle = globals.camera.xyz;
    var place: AroundPlace;
    var hit: AroundPlace;
    var deep = 0.0;
    var low = 0.0;
    var high = 0.0;
    var in_front = true;
    var thick = 0.0;
    var found = false;
    var halves = 0;
    var count = 1;
    for (var k = 0; k < AROUND_STEPS + AROUND_HALVES * 2; k++) {
        let part = select(f32(count) / f32(AROUND_STEPS), (low + high) * 0.5, halves > 0);
        let angle = whole * min(part, 0.998);
        let at = world + ray * near * sin(angle) / sin(whole - angle);
        place = look_around(normalize(at - middle));
        middle = place.middle;
        let behind = distance(at, middle) - place.away * 1.02 - 0.04;
        if halves > 0 {
            if behind > 0.0 {
                high = part;
                hit = place;
                deep = behind;
            } else {
                low = part;
            }
            halves -= 1;
            if halves > 0 {
                continue;
            }
            // Far behind means that the ray passed behind something.
            thick = hit.away * 0.04 + 0.1;
            if deep < thick + AROUND_THICK {
                found = true;
                break;
            }
            in_front = false;
        } else if behind > 0.0 && in_front {
            high = part;
            hit = place;
            deep = behind;
            halves = AROUND_HALVES;
            continue;
        } else {
            in_front = behind <= 0.0;
            low = part;
        }
        count += 1;
        if count > AROUND_STEPS {
            break;
        }
    }
    if !found {
        return vec4<f32>(0.0);
    }
    // Out here and not in the loop: the older compiler of DirectX 12 writes out
    // loops that have others inside, and gives up on this one.
    let seen = around_blurred(hit, blur);
    let solid = 1.0 - smoothstep(thick, thick + AROUND_THICK, deep);
    return vec4<f32>(seen.rgb, hit.there * seen.a * solid);
}

// The image of the flat mirror at a place in its pixels. Blended by hand, because
// the map cannot be read smoothly everywhere.
fn flat_color(at: vec2<f32>) -> vec3<f32> {
    let part = globals.mirror[1];
    let place = clamp(at, vec2<f32>(0.5), part.zw - 0.5) - 0.5;
    let low = vec2<i32>(floor(place));
    let high = min(low + 1, vec2<i32>(part.zw) - 1);
    let corner = vec2<i32>(part.xy);
    let share = fract(place);
    let top = mix(textureLoad(extra_map, corner + low, 0).rgb,
        textureLoad(extra_map, corner + vec2<i32>(high.x, low.y), 0).rgb, share.x);
    let bottom = mix(textureLoad(extra_map, corner + vec2<i32>(low.x, high.y), 0).rgb,
        textureLoad(extra_map, corner + high, 0).rgb, share.x);
    return mix(top, bottom, share.y);
}

// How far bumps move the image of the flat mirror, in meters, and how far the
// roughest surface spreads it, as a share of the picture's height.
const FLAT_BUMPS: f32 = 2.0;
const FLAT_SPREAD: f32 = 0.012;

// What the flat mirror shows: the scene as it is seen from behind it. Alpha is 0
// for everything that does not lie in its plane.
fn flat_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    if globals.mirror[2].y < 0.5 {
        return vec4<f32>(0.0);
    }
    let plane = globals.mirror[0];
    let away = abs(dot(plane.xyz, world) + plane.w) / globals.mirror[2].x;
    let there = (1.0 - smoothstep(0.5, 1.0, away)) * smoothstep(0.75, 0.9, dot(n, plane.xyz));
    if there <= 0.0 {
        return vec4<f32>(0.0);
    }
    let bump = n - plane.xyz * dot(n, plane.xyz);
    let seen = globals.view_proj * vec4<f32>(world + bump * FLAT_BUMPS, 1.0);
    // The camera behind it does not exchange left and right, as mirrors do.
    let size = globals.mirror[1].zw;
    let at = (vec2<f32>(0.5) - seen.xy / max(seen.w, 0.001) * 0.5) * size;
    let spread = blur * FLAT_SPREAD * size.y;
    var color = flat_color(at);
    if spread > 0.3 {
        color = (color
            + flat_color(at + vec2<f32>(spread, spread * 0.6))
            + flat_color(at + vec2<f32>(-spread * 0.6, spread))
            + flat_color(at + vec2<f32>(-spread, -spread * 0.6))
            + flat_color(at + vec2<f32>(spread * 0.6, -spread))) / 5.0;
    }
    return vec4<f32>(color, there);
}

// What a surface mirrors: what is on the screen as sharp as there, and the rest
// from the small picture of the surroundings. See screen_image for the rest.
fn mirror_image(world: vec3<f32>, n: vec3<f32>, blur: f32) -> vec4<f32> {
    let flat_one = flat_image(world, n, blur);
    if flat_one.a >= 0.999 {
        return flat_one;
    }
    var near = screen_image(world, n, blur);
    near = vec4<f32>(mix(near.rgb, flat_one.rgb, flat_one.a), max(near.a, flat_one.a));
    let from_camera = normalize(world - globals.camera.xyz);
    if near.a >= 0.999 || lens_depth(from_camera) > 0.0 {
        return near;
    }
    let other = around_image(world, reflect(from_camera, n), blur);
    let rest = (1.0 - near.a) * other.a;
    let all = near.a + rest;
    return vec4<f32>((near.rgb * near.a + other.rgb * rest) / max(all, 0.0001), all);
}

// Takes over one side of the surroundings, with the distance of everything.
@fragment
fn fs_around(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let color = textureSampleLevel(scene_color, trail_sampler, uv, 0.0).rgb;
    let place = scene_place(uv);
    let away = distance(place.world, globals.camera.xyz);
    let is_sky = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x >= 1.0;
    // Single glaring points would sparkle in a picture this small.
    return vec4<f32>(min(color, vec3<f32>(8.0)), select(away / (away + AROUND_HALF), 1.0, is_sky));
}
