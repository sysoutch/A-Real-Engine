// Sprites with pictures of an object from all around, see views.rs. Their material holds
// what `SpriteViews::sheet` gives in place of planes that cut it:
//   cuts[0]  columns, rows, sides, heights
//   cuts[1]  sides that are in the image, lowest and highest angle, and in one number how
//            much they are squeezed (hundredths, times two) and how softly they blend
//   cuts[2]  where the object is in a picture, how far it reaches to the side and ahead
//   cuts[3]  width and height of a picture in meters, meters of depth, how far it reaches
//            below its place
// The depth is 0 if the pictures have none, and below 0 if they are shown as they are.
//
// A sprite is flat, but every pixel gets the depth of the place that it shows. So things
// can stand on it, stick into it, and go behind a part of it.

struct ViewVaryings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    // See `picked_view`.
    @location(3) @interpolate(flat) view: vec4<f32>,
    @location(4) @interpolate(flat) right: vec3<f32>,
    @location(5) @interpolate(flat) up: vec3<f32>,
    // Where the object is, and how far it reaches.
    @location(6) @interpolate(flat) origin: vec4<f32>,
    // From how far above it is seen, and from how far away, 0 for endlessly. Below 0 it does
    // not turn to the eye and is as flat as it looks.
    @location(7) @interpolate(flat) eye: vec2<f32>,
    // How large a meter of its own is in the world: to the right, up and toward the eye.
    @location(8) @interpolate(flat) meter: vec3<f32>,
};

fn is_view() -> bool {
    return material.slant.z < -0.5;
}

// Takes the number of `SpriteViews::pick` apart: the side, the row of sides, and how far
// it is to the next side and to the next height.
fn picked_view(packed: f32) -> vec4<f32> {
    let whole = u32(packed + 0.5);
    let sides = u32(material.cuts[0].z);
    let picture = whole >> 14u;
    return vec4<f32>(
        f32(picture % sides), f32(picture / sides),
        f32((whole >> 7u) & 127u) / 128.0, f32(whole & 127u) / 128.0);
}

// The sprite is larger than its pictures if what is close to the eye could stand out.
fn grown_uv(uv: vec2<f32>, grown: f32) -> vec2<f32> {
    return material.cuts[2].xy + (uv - material.cuts[2].xy) * grown;
}

@vertex
fn vs_views(v: VertexIn, i: InstanceIn) -> ViewVaryings {
    let m = model_matrix(i);
    let mesh = mesh_varyings(v, i, m);
    var out: ViewVaryings;
    out.clip = mesh.clip;
    out.world = mesh.world;
    out.uv = grown_uv(v.uv, i.region.w);
    out.eye = i.region.yz;
    out.color = i.color;
    out.view = picked_view(i.region.x);
    out.right = normalize(m[0].xyz);
    out.up = normalize(m[1].xyz);
    out.meter = vec3<f32>(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz)) / i.region.w;
    out.origin = vec4<f32>(m[3].xyz, picture_reach() * max(out.meter.x, out.meter.y));
    return out;
}

// How far the object reaches from its place, in meters of its own.
fn picture_reach() -> f32 {
    return length(material.cuts[2].zw) + material.cuts[3].w;
}

// The line of sight through a place of the sprite, which is flat at z = 0.
fn view_way(place: vec2<f32>, eye: vec2<f32>) -> vec3<f32> {
    return normalize(select(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(place, -eye.y), eye.y > 0.0));
}

// How much of the second of two pictures shows.
fn view_share(way: f32) -> f32 {
    let soft = (material.cuts[1].w - 2.0 * floor(material.cuts[1].w * 0.5)) * 0.5;
    if soft < 0.005 {
        return step(0.5, way);
    }
    return smoothstep(0.5 - soft, 0.5 + soft, way);
}

// About how wide the object is from a side. See `SpriteViews::width`.
fn object_width(around: f32) -> f32 {
    let parts = abs(material.cuts[2].zw * vec2<f32>(cos(around), sin(around)));
    return max(parts.x + parts.y + length(parts), 0.0001);
}

// Where its lower and its upper edge are, from so far above. See `SpriteViews::edges`.
fn object_edges(around: f32, above: f32) -> vec2<f32> {
    let parts = abs(material.cuts[2].zw * vec2<f32>(sin(around), cos(around)));
    let deep = (parts.x + parts.y) * sin(above);
    let high = material.cuts[2].y * material.cuts[3].y / max(cos(material.cuts[1].y), 0.1);
    return vec2<f32>(-deep - material.cuts[3].w * cos(above), max(high * cos(above) + 0.5 * deep, deep));
}

// From a place of the sprite to where that is in a picture, which was taken from `side`
// and `row`, in radians. The object is wider and higher from the eye than in there.
fn unsqueezed(place: vec2<f32>, around: f32, side: f32, above: f32, row: f32) -> vec2<f32> {
    let much = floor(material.cuts[1].w * 0.5) / 100.0;
    if much <= 0.0 {
        return place;
    }
    // From straight above, it turns instead.
    let level = cos(above) * cos(above);
    var out = place;
    out.x /= mix(1.0, object_width(around) / object_width(side), much * level);
    if material.cuts[0].w > 1.5 {
        let seen = object_edges(around, clamp(above, material.cuts[1].y, material.cuts[1].z));
        let taken = object_edges(around, row);
        let now = mix(taken, seen, much);
        out.y = taken.x + (place.y - now.x) * (taken.y - taken.x) / max(now.y - now.x, 0.0001);
    }
    return out;
}

struct ViewPlace {
    // In the whole image.
    uv: vec2<f32>,
    inside: f32,
    // From the sprite to this picture, and -1 if that is mirrored.
    turn: mat3x3<f32>,
    side: f32,
    // How sure it is that this picture shows it.
    trust: f32,
    // From 0 to 1, how much the line of sight goes sideways through the picture.
    askew: f32,
    // How far behind the sprite it is on the line of sight. Below 0 it is in front of it.
    along: f32,
};

fn turned_x(angle: f32) -> mat3x3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, c, s), vec3<f32>(0.0, -s, c));
}

fn turned_y(angle: f32) -> mat3x3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return mat3x3<f32>(vec3<f32>(c, 0.0, -s), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(s, 0.0, c));
}

fn turned_z(angle: f32) -> mat3x3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return mat3x3<f32>(vec3<f32>(c, s, 0.0), vec3<f32>(-s, c, 0.0), vec3<f32>(0.0, 0.0, 1.0));
}

// Where a place in meters from the object is in a picture, from 0 to 1.
fn in_picture(place: vec2<f32>, side: f32) -> vec2<f32> {
    return material.cuts[2].xy + vec2<f32>(place.x * side, -place.y) / material.cuts[3].xy;
}

// And in the whole image, half a pixel away from its neighbors.
fn in_sheet(at: vec2<f32>, cell: vec2<f32>) -> vec2<f32> {
    let half_pixel = 0.5 * material.cuts[0].xy / vec2<f32>(textureDimensions(normal_texture));
    return (cell + clamp(at, half_pixel, 1.0 - half_pixel)) / material.cuts[0].xy;
}

// The pictures know how deep everything is in them. So this follows the line of sight
// through one until it meets the object, as parallax mapping does with a height map.
// In meters, z is toward whoever took the picture. The last number is 0 if it meets nothing.
// Behind an edge the picture does not know what is there, and it is close to 0.
const VIEW_STEPS: i32 = 12;
const VIEW_HALVES: i32 = 4;
const UNKNOWN: f32 = 0.01;
// How far behind what is in the picture that begins, as a part of all its depth.
const HIDDEN_FROM: f32 = 0.0125;
const HIDDEN_TO: f32 = 0.05;
// How far sideways a line of sight goes on each meter before the outline of a picture
// says nothing anymore about what is behind it.
const ASKEW_FROM: f32 = 0.03;
const ASKEW_TO: f32 = 0.1;
// How far in front of the ground it is at least, as a part of how far it reaches.
const GROUND_ROOM: f32 = 0.01;
// How far toward the sun shadows are looked for, as a part of that too. Pictures that are
// shown as they are fit less to what the sun sees.
const SHADOW_ROOM: f32 = 0.06;
const FEW_SIDES: f32 = 8.0;
const SHADOW_ROOM_AS_IS: f32 = 0.2;
// The box around the object is a little larger than it.
const BOX_ROOM: f32 = 1.02;

struct ViewHit {
    place: vec3<f32>,
    solid: f32,
    trust: f32,
    along: f32,
};

// Between which distances a line goes through the box around the object, seen from this
// side and height. The steps are all in there, or they would miss its corners.
fn in_view_box(place: vec3<f32>, ray: vec3<f32>, around: f32, above: f32) -> vec2<f32> {
    let to_object = turned_y(around) * turned_x(-above);
    let start = to_object * place;
    let way = to_object * ray;
    // The highest place it can have and still be in its lowest pictures.
    let top = material.cuts[2].y * material.cuts[3].y / max(cos(material.cuts[1].y), 0.1);
    let wide = material.cuts[2].zw * BOX_ROOM;
    let low = vec3<f32>(-wide.x, -material.cuts[3].w - 0.01 * top, -wide.y);
    let high = vec3<f32>(wide.x, top, wide.y);
    let safe = select(way, vec3<f32>(0.0001), abs(way) < vec3<f32>(0.0001));
    let first = (low - start) / safe;
    let second = (high - start) / safe;
    let near = min(first, second);
    let far = max(first, second);
    return vec2<f32>(max(near.x, max(near.y, near.z)), min(far.x, min(far.y, far.z)));
}

// `reach` is what `in_view_box` gives.
fn view_hit(
    start: vec3<f32>, ray: vec3<f32>, reach: vec2<f32>, cell: vec2<f32>, side: f32,
    pixel_x: vec2<f32>, pixel_y: vec2<f32>
) -> ViewHit {
    let deep = material.cuts[3].z;
    var out: ViewHit;
    out.trust = 1.0;
    if reach.x >= reach.y {
        return out;
    }
    var step = (reach.y - reach.x) / f32(VIEW_STEPS);
    var along = reach.x + step * 0.5;
    var halves = 0;
    var apart = 0.0;
    // First in even steps until it is inside, then half a step back or on, and so on.
    for (var k = 0; k < VIEW_STEPS + VIEW_HALVES + 1; k++) {
        let place = start + ray * along;
        let uv = in_sheet(in_picture(place.xy, side), cell);
        let stored = textureSampleGrad(normal_texture, color_sampler, uv, pixel_x, pixel_y).a;
        let below = (stored - 0.5) * deep - place.z;
        let inside = stored > 0.004 && below >= 0.0;
        if inside {
            out.solid = 1.0;
            out.place = place;
            out.along = along;
            apart = below;
        }
        if out.solid > 0.5 {
            if halves == VIEW_HALVES {
                break;
            }
            halves += 1;
            step *= 0.5;
            along += select(step, -step, inside);
        } else {
            along += step;
            if along > reach.y {
                break;
            }
        }
    }
    let hidden = smoothstep(HIDDEN_FROM, HIDDEN_TO, apart / deep);
    out.trust = mix(1.0, UNKNOWN, hidden * out.solid);
    return out;
}

// Where a place of the sprite is in the picture of a side. The object is turned by
// `angle` more than in there, which was taken from `above`. `eye` is that of `ViewVaryings`, and
// `around` from where it is seen.
fn view_place(
    uv: vec2<f32>, side: f32, row: f32, angle: f32, above: f32, eye: vec2<f32>,
    around: f32, pixel_x: vec2<f32>, pixel_y: vec2<f32>
) -> ViewPlace {
    var out: ViewPlace;
    let sheet = material.cuts[0];
    // The next one after the last is the first.
    var column = side - select(0.0, sheet.z, side > sheet.z - 0.5);
    out.side = 1.0;
    if column > material.cuts[1].x - 0.5 {
        column = sheet.z - column;
        out.side = -1.0;
    }
    let picture = row * material.cuts[1].x + column;
    let line = floor((picture + 0.5) / sheet.x);
    let cell = vec2<f32>(picture - line * sheet.x, line);
    let foot = material.cuts[2].xy;
    var place = vec3<f32>((uv.x - foot.x) * material.cuts[3].x, (foot.y - uv.y) * material.cuts[3].y, 0.0);
    out.inside = 1.0;
    out.trust = 1.0;
    let way = view_way(place.xy, eye);
    if material.cuts[3].z > 0.0 {
        out.turn = turned_x(above) * turned_y(-angle) * turned_x(-eye.x);
        let reach = in_view_box(place, way, around, eye.x);
        let ray = out.turn * way;
        let hit = view_hit(out.turn * place, ray, reach, cell, out.side, pixel_x, pixel_y);
        out.askew = smoothstep(ASKEW_FROM, ASKEW_TO, length(ray.xy)) * hit.solid;
        place = hit.place;
        out.inside = hit.solid;
        out.trust = hit.trust;
        out.along = hit.along;
    } else {
        // From above, the picture turns with the object. From the side it does not.
        let lift = sin(above);
        out.turn = turned_z(-angle * lift * lift);
        place = out.turn * vec3<f32>(unsqueezed(place.xy, around, around + angle, eye.x, above), 0.0);
    }
    let at = in_picture(place.xy, out.side);
    out.inside *= select(0.0, 1.0, all(at > vec2<f32>(0.0)) && all(at < vec2<f32>(1.0)));
    let half_pixel = 0.5 * sheet.xy / vec2<f32>(textureDimensions(color_texture));
    out.uv = (cell + clamp(at, half_pixel, 1.0 - half_pixel)) / sheet.xy;
    if material.cuts[3].z < 0.0 {
        let stored = textureSampleGrad(normal_texture, color_sampler, out.uv, pixel_x, pixel_y).a;
        if stored > 0.004 {
            out.along = (stored - 0.5) * -material.cuts[3].z / way.z;
        }
    }
    return out;
}

// How much a picture counts where it is this solid. A line that comes in over its outline
// meets an empty rim first. The picture does not know what is behind that, such as the
// roof of a car that it shows from the side, so another one may.
fn known_share(place: ViewPlace, solid: f32) -> f32 {
    return place.trust * mix(1.0, UNKNOWN, place.askew * (1.0 - solid));
}

struct ViewMix {
    // Side and row of the four pictures around the view, and how much of each shows.
    shares: vec4<f32>,
    step: f32,
    // From how far above the lower and the upper row are.
    above: vec2<f32>,
};

fn view_mix(view: vec4<f32>) -> ViewMix {
    var out: ViewMix;
    let sheet = material.cuts[0];
    let more = vec2<f32>(view_share(view.z), view_share(view.w));
    out.shares = vec4<f32>(
        (1.0 - more.x) * (1.0 - more.y), more.x * (1.0 - more.y),
        (1.0 - more.x) * more.y, more.x * more.y);
    out.step = 6.2831853 / sheet.z;
    let height = view.y - floor(view.y / sheet.w) * sheet.w;
    let each = (material.cuts[1].z - material.cuts[1].y) / max(sheet.w - 1.0, 1.0);
    out.above = material.cuts[1].y + vec2<f32>(height, min(height + 1.0, sheet.w - 1.0)) * each;
    return out;
}

// The four pictures are asked for their share. If what was there is hidden in those that
// count, the others are asked too, so there are two turns.
fn asked_share(share: f32, turn: i32, so_far: f32) -> f32 {
    let counts = share > 0.002;
    if turn < 4 {
        return select(0.0, share, counts);
    }
    return select(0.0, 0.25, !counts && so_far < 0.5 && material.cuts[3].z > 0.0);
}

fn view_place_of(
    uv: vec2<f32>, view: vec4<f32>, eye: vec2<f32>, parts: ViewMix, k: i32,
    pixel_x: vec2<f32>, pixel_y: vec2<f32>
) -> ViewPlace {
    let next = f32(k & 1);
    let higher = f32(k >> 1u);
    return view_place(
        uv, view.x + next, view.y + higher, (view.z - next) * parts.step,
        select(parts.above.x, parts.above.y, k > 1), eye,
        -(view.x + view.z) * parts.step, pixel_x, pixel_y);
}

// Pictures from another height, and the few steps of their depth, would let the lower edge
// sink into the ground. So nothing is further away than the ground that the object stands on.
// `along` is that of `ViewPlace`.
fn before_ground(uv: vec2<f32>, eye: vec2<f32>, along: f32) -> f32 {
    let foot = material.cuts[2].xy;
    let place = (uv - foot) * vec2<f32>(material.cuts[3].x, -material.cuts[3].y);
    let way = view_way(place, eye);
    let falls = -(way.y * cos(eye.x) + way.z * sin(eye.x));
    if falls < 0.01 {
        return along;
    }
    let reach = picture_reach();
    let ground = (place.y * cos(eye.x) + material.cuts[3].w) / falls - GROUND_ROOM * reach;
    return min(along, max(ground, -reach));
}

// Where the place is that a pixel shows.
fn view_world(in: ViewVaryings, along: f32) -> vec3<f32> {
    if material.cuts[3].z == 0.0 || in.eye.y < 0.0 {
        return in.world;
    }
    let foot = material.cuts[2].xy;
    let place = (in.uv - foot) * vec2<f32>(material.cuts[3].x, -material.cuts[3].y);
    let way = view_way(place, in.eye) * before_ground(in.uv, in.eye, along) * in.meter;
    return in.world + in.right * way.x + in.up * way.y + cross(in.right, in.up) * way.z;
}

fn view_pixel_depth(world: vec3<f32>) -> f32 {
    let clip = globals.view_proj * vec4<f32>(world, 1.0);
    return clamp(clip.z / clip.w, 0.0, 1.0);
}

struct ViewShape {
    alpha: f32,
    along: f32,
};

// How solid it is and where, for shadows and the depth of the scene.
fn view_shape(uv: vec2<f32>, view: vec4<f32>, eye: vec2<f32>) -> ViewShape {
    let pixel_x = dpdx(uv) / material.cuts[0].xy;
    let pixel_y = dpdy(uv) / material.cuts[0].xy;
    let parts = view_mix(view);
    var alpha = 0.0;
    var along = 0.0;
    var all_shares = 0.0;
    var asked = 0.0;
    for (var turn = 0; turn < 8; turn++) {
        let k = turn & 3;
        let share = asked_share(parts.shares[k], turn, asked);
        if share > 0.0 {
            let place = view_place_of(uv, view, eye, parts, k, pixel_x, pixel_y);
            let seen = textureSampleGrad(color_texture, color_sampler, place.uv, pixel_x, pixel_y).a;
            let counts = share * known_share(place, seen);
            let solid = seen * place.inside * counts;
            alpha += solid;
            along += place.along * solid;
            all_shares += counts;
            asked += share * place.trust;
        }
    }
    return ViewShape(alpha / max(all_shares, 0.0001), along / max(alpha, 0.0001));
}

struct ViewSurface {
    color: vec4<f32>,
    // In the plane of the sprite: right, up and out of it.
    n: vec3<f32>,
    along: f32,
};

fn view_surface(uv: vec2<f32>, view: vec4<f32>, eye: vec2<f32>) -> ViewSurface {
    let pixel_x = dpdx(uv) / material.cuts[0].xy;
    let pixel_y = dpdy(uv) / material.cuts[0].xy;
    let parts = view_mix(view);
    var color = vec4<f32>(0.0);
    var n = vec3<f32>(0.0);
    var along = 0.0;
    var all_shares = 0.0;
    var asked = 0.0;
    for (var turn = 0; turn < 8; turn++) {
        let k = turn & 3;
        let share = asked_share(parts.shares[k], turn, asked);
        if share > 0.0 {
            let place = view_place_of(uv, view, eye, parts, k, pixel_x, pixel_y);
            let seen = textureSampleGrad(color_texture, color_sampler, place.uv, pixel_x, pixel_y);
            var bump = read_bump(textureSampleGrad(normal_texture, color_sampler, place.uv, pixel_x, pixel_y).xyz);
            bump.x *= place.side;
            // Back from the picture, so by the matrix the other way round.
            let turned = bump * place.turn;
            let counts = share * known_share(place, seen.a);
            let solid = seen.a * place.inside * counts;
            all_shares += counts;
            asked += share * place.trust;
            color += vec4<f32>(seen.rgb * solid, solid);
            n += turned * solid;
            along += place.along * solid;
        }
    }
    var out: ViewSurface;
    out.color = vec4<f32>(color.rgb / max(color.a, 0.0001), color.a / max(all_shares, 0.0001));
    out.n = normalize(vec3<f32>(n.xy, max(n.z, 0.0001)));
    out.along = along / max(color.a, 0.0001);
    return out;
}

// What the light needs to know. What the sun sees is another picture, which never fits
// quite, so shadows are looked for a little toward the sun.
fn view_lit(in: ViewVaryings, seen: ViewSurface, world: vec3<f32>) -> LitSurface {
    let ahead = cross(in.right, in.up);
    var out: LitSurface;
    out.base = seen.color * material.color * in.color;
    out.n = normalize(in.right * seen.n.x + in.up * seen.n.y + ahead * seen.n.z);
    out.geometric = out.n;
    out.shading = 1.0;
    out.metallic = material.params.x;
    out.roughness = material.params.y;
    out.glow = vec3<f32>(0.0);
    out.thin = 0.0;
    let sun = globals.sun_direction.xyz;
    var room = in.origin.w * select(SHADOW_ROOM, SHADOW_ROOM_AS_IS, material.cuts[3].z < 0.0);
    if material.cuts[3].z == 0.0 || in.eye.y < 0.0 || (material.cuts[3].z < 0.0 && material.cuts[0].z <= FEW_SIDES) {
        // It is flat, and would lie in its own shadow. With few sides, the picture that the
        // sun sees is turned so much further that its shadow would be a patch on it.
        room = max(in.origin.w * 2.0 - dot(world - in.origin.xyz, sun), 0.0);
    }
    shadow_shift = sun * room;
    return out;
}

fn view_varyings(in: ViewVaryings, world: vec3<f32>, n: vec3<f32>) -> Varyings {
    var out: Varyings;
    out.clip = in.clip;
    out.world = world;
    out.normal = n;
    out.uv = in.uv;
    out.color = in.color;
    out.origin = in.origin.xyz;
    out.spot = in.uv;
    return out;
}

struct ViewPixel {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_views(in: ViewVaryings) -> ViewPixel {
    let seen = view_surface(in.uv, in.view, in.eye);
    let world = view_world(in, seen.along);
    let s = view_lit(in, seen, world);
    return ViewPixel(lit_picture(view_varyings(in, world, s.n), s), view_pixel_depth(world));
}

fn solid_view_depth(in: ViewVaryings) -> f32 {
    let shape = view_shape(in.uv, in.view, in.eye);
    if shape.alpha * in.color.a * material.color.a < material.options.x {
        discard;
    }
    return view_pixel_depth(view_world(in, shape.along));
}

// Only the depth, for shadows and the depth of the scene.
@fragment
fn fs_views_depth(in: ViewVaryings) -> @builtin(frag_depth) f32 {
    return solid_view_depth(in);
}

// Its depth is too rough to blend it softly with what it touches, so it is no thing.
@fragment
fn fs_views_object(in: ViewVaryings) -> ViewPixel {
    let depth = solid_view_depth(in);
    return ViewPixel(vec4<f32>(0.0, 0.0, 0.0, 1.0), depth);
}

@fragment
fn fs_views_simple(in: ViewVaryings) -> ViewPixel {
    let seen = view_surface(in.uv, in.view, in.eye);
    let world = view_world(in, seen.along);
    let depth = view_pixel_depth(world);
    let s = view_lit(in, seen, world);
    if s.base.a < material.options.x {
        discard;
    }
    if material.options.y > 0.5 {
        let plain = encode_target(clamp(s.base.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
        return ViewPixel(vec4<f32>(plain, 1.0), depth);
    }
    let lit = max(dot(s.n, globals.sun_direction.xyz), 0.0) * shadow_on(world, s.n);
    let light = simple_light(s.base.rgb, world, s.n, lit) + simple_lamps(s.base.rgb, s.n, world);
    return ViewPixel(vec4<f32>(simple_fog(light, world), 1.0), depth);
}
