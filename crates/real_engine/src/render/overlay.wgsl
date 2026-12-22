// Rectangles on top of the finished picture, for user interfaces.

struct Screen {
    size: vec2<f32>,
    // 1 if the target needs sRGB encoding.
    encode: f32,
    unused: f32,
};

@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var picture_sampler: sampler;

struct Quad {
    @location(0) rect: vec4<f32>,         // left, top, width, height in pixels
    @location(1) region: vec4<f32>,       // part of the picture
    @location(2) color: vec4<f32>,
    @location(3) border_color: vec4<f32>,
    @location(4) shape: vec2<f32>,        // corner radius, border width
};

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) part: vec2<f32>,
    @location(1) @interpolate(flat, either) size: vec2<f32>,
    @location(2) @interpolate(flat, either) region: vec4<f32>,
    @location(3) @interpolate(flat, either) color: vec4<f32>,
    @location(4) @interpolate(flat, either) border_color: vec4<f32>,
    @location(5) @interpolate(flat, either) shape: vec2<f32>,
};

@vertex
fn vs_overlay(@builtin(vertex_index) index: u32, quad: Quad) -> Varyings {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    let part = corners[index];
    let place = (quad.rect.xy + part * quad.rect.zw) / screen.size;
    var out: Varyings;
    out.position = vec4<f32>(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    out.part = part;
    out.size = quad.rect.zw;
    out.region = quad.region;
    out.color = quad.color;
    out.border_color = quad.border_color;
    out.shape = quad.shape;
    return out;
}

fn encode(color: vec3<f32>) -> vec3<f32> {
    let low = color * 12.92;
    let high = 1.055 * pow(max(color, vec3<f32>(0.0031308)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, color <= vec3<f32>(0.0031308));
}

@fragment
fn fs_overlay(in: Varyings) -> @location(0) vec4<f32> {
    // Staying half a pixel inside keeps neighbours in the picture out.
    let margin = 0.5 / vec2<f32>(textureDimensions(picture));
    let low = min(in.region.xy, in.region.zw) + margin;
    let high = max(max(in.region.xy, in.region.zw) - margin, low);
    let uv = clamp(mix(in.region.xy, in.region.zw, in.part), low, high);
    let fill = textureSample(picture, picture_sampler, uv) * in.color;

    let corner = in.shape.x;
    let border = in.shape.y;
    let middle = in.size * 0.5;
    let beyond = abs(in.part * in.size - middle) - middle + corner;
    // How far outside the rounded rectangle, in pixels.
    let outside = length(max(beyond, vec2<f32>(0.0))) + min(max(beyond.x, beyond.y), 0.0) - corner;
    var color = vec4<f32>(fill.rgb * fill.a, fill.a);
    if border > 0.0 {
        let line = vec4<f32>(in.border_color.rgb * in.border_color.a, in.border_color.a);
        color = mix(color, line, clamp(outside + border + 0.5, 0.0, 1.0));
    }
    var plain = clamp(color.rgb / max(color.a, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    if screen.encode > 0.5 {
        plain = encode(plain);
    }
    return vec4<f32>(plain, color.a * clamp(0.5 - outside, 0.0, 1.0));
}
