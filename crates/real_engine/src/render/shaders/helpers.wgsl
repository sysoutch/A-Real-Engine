// Small tools for all shaders: matrices, bones, random numbers, how light is kept, and
// distances.

fn model_matrix(i: InstanceIn) -> mat4x4<f32> {
    return mat4x4<f32>(i.m0, i.m1, i.m2, i.m3);
}

fn bone_row(index: u32) -> vec4<f32> {
    return textureLoad(bone_texture, vec2<i32>(i32(index % 1024u), 64 + i32(index / 1024u)), 0);
}

// Where the bones put a vertex. The instance tells where its bones start.
fn skin_matrix(i: InstanceIn, b: BonesIn) -> mat4x4<f32> {
    let first = u32(i.region.x);
    let weights = b.weights / max(dot(b.weights, vec4<f32>(1.0)), 0.0001);
    var x = vec4<f32>(0.0);
    var y = vec4<f32>(0.0);
    var z = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let weight = weights[k];
        if weight > 0.0 {
            let start = first + b.bones[k] * 3u;
            x += bone_row(start) * weight;
            y += bone_row(start + 1u) * weight;
            z += bone_row(start + 2u) * weight;
        }
    }
    return transpose(mat4x4<f32>(x, y, z, vec4<f32>(0.0, 0.0, 0.0, 1.0)));
}

// The normal of a point of a mesh, which `packed.rs` folded onto a square.
fn unfold(place: vec2<f32>) -> vec3<f32> {
    let height = 1.0 - abs(place.x) - abs(place.y);
    let under = max(-height, 0.0);
    let side = select(vec2<f32>(under), vec2<f32>(-under), place >= vec2<f32>(0.0));
    return normalize(vec3<f32>(place + side, height));
}

// Correct for uneven and negative scale without needing an inverse matrix.
fn world_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let x = m[0].xyz;
    let y = m[1].xyz;
    let z = m[2].xyz;
    let mirrored = dot(x, cross(y, z)) < 0.0;
    return select(1.0, -1.0, mirrored)
        * normalize(cross(y, z) * n.x + cross(z, x) * n.y + cross(x, y) * n.z);
}

// The random number of a cell, and those of the cells right of it, below it and
// below that one. They repeat after 256 cells and are kept four rows in one.
fn random_cell(cell: vec2<i32>) -> vec4<f32> {
    let at = cell & vec2<i32>(255);
    return textureLoad(bone_texture, vec2<i32>(at.x + (at.y & 3) * 256, at.y >> 2u), 0);
}

// A random number for every whole cell, also with an offset that is not whole.
fn hash2(p: vec2<f32>) -> f32 {
    return random_cell(vec2<i32>(floor(p + 0.05))).x;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    // The cell itself, the one right of it, and the two below.
    let c = random_cell(vec2<i32>(i));
    return mix(mix(c.x, c.y, u.x), mix(c.z, c.w, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 17.0) * 0.3 + noise(p * 4.3 + 41.0) * 0.15;
}

// How film shows light: bright things get paler, and nothing gets brighter than
// white. "ACES curve fit" by Krzysztof Narkowicz.
fn film(light: vec3<f32>) -> vec3<f32> {
    if globals.light_above.w > 0.5 {
        return light;
    }
    let x = light * 0.8;
    return (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
}

// The light that `film` shows as white.
const WHITE: f32 = 9.052;
// The most that a picture with true light holds, as `store_light` writes it.
const BRIGHTEST: f32 = 4.0;

// The light that `film` makes this of.
fn light_behind(shown: vec3<f32>) -> vec3<f32> {
    if globals.light_above.w > 0.5 {
        return shown;
    }
    let y = min(shown, vec3<f32>(1.0));
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    return (sqrt(b * b + 0.56 * a * y) - b) / (1.6 * a);
}

// Whether the picture that is being drawn keeps how bright things really are.
// `fs_finish` turns it into one for the screen. Without that, shaders write what
// the screen shows, and everything above white is white.
fn keeps_light() -> bool {
    return globals.detail.w > 0.5;
}

// Light the way pictures keep it: as film would show it, so that see-through
// things and smooth edges look the same whether or not a picture keeps true
// light. What is brighter than white goes on above 1, where film would stop.
// `stored_light` gives the light back.
fn store_light(light: vec3<f32>) -> vec3<f32> {
    let shown = film(light);
    if !keeps_light() {
        return clamp(shown, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let above = sqrt(max(light, vec3<f32>(0.0)) / WHITE);
    if globals.light_above.w > 0.5 {
        return clamp(light, vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
    }
    return clamp(select(shown, above, light > vec3<f32>(WHITE)), vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
}

// The color of a surface without light, as the screen shows it.
fn unlit_color(color: vec3<f32>) -> vec3<f32> {
    if material.options.y > 1.5 {
        return store_light(max(color, vec3<f32>(0.0)));
    }
    return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn stored_light(stored: vec3<f32>) -> vec3<f32> {
    let kept = clamp(stored, vec3<f32>(0.0), vec3<f32>(BRIGHTEST));
    if globals.light_above.w > 0.5 {
        return kept;
    }
    return select(light_behind(kept), kept * kept * WHITE, kept > vec3<f32>(1.0));
}

fn encode_target(color: vec3<f32>) -> vec3<f32> {
    if globals.sky.a < 0.5 {
        return color;
    }
    return select(
        1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - 0.055,
        color * 12.92,
        color <= vec3<f32>(0.0031308));
}

// The distance from the camera that a stored depth stands for.
fn view_depth(depth: f32) -> f32 {
    return (globals.depth.x + globals.depth.y * depth) / (globals.depth.z + globals.depth.w * depth);
}

// The distance of the solid thing behind a pixel. Far away without scene depth.
fn scene_distance(pixel: vec2<f32>) -> f32 {
    if globals.occlusion.z < 0.5 {
        return 100000.0;
    }
    let size = vec2<f32>(textureDimensions(scene_depth));
    return view_depth(textureSampleLevel(scene_depth, depth_sampler, pixel / size, 0.0).x);
}
