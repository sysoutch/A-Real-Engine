use real_engine::prelude::Shader;

use super::*;

const PLAIN: &str = "void main() { gl_FragColor = vec4(1.0); }";
const STILL: &str = "\
varying vec2 vUv;
void main() {
    vUv = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}";

/// Translates it, and lets the same checker look at it that graphics cards
/// use.
fn works(corners: &str, pixels: &str, pictures: Vec<Picture>) -> Translated {
    let made = translate(corners, pixels, pictures).unwrap_or_else(|error| panic!("{error}"));
    let problem = Shader::whole(made.program.clone()).problem;
    if let Some(problem) = problem {
        let lines = made.program.code.lines().enumerate();
        let text: Vec<_> = lines
            .map(|(at, line)| format!("{} {line}", at + 1))
            .collect();
        panic!("{problem}\n{}", text.join("\n"));
    }
    made
}

fn picture(name: &str, at: Option<usize>, flipped: bool) -> Picture {
    Picture {
        name: name.into(),
        at,
        flipped,
        data: false,
        usual: at.is_some(),
        sharp: false,
        from_screen: false,
        behind: false,
    }
}

#[test]
fn small_shaders_of_both_kinds_work() {
    works(STILL, PLAIN, Vec::new());
    let modern = "\
        in vec2 vUv;
        out highp vec4 shown;
        void main() { shown = vec4(vUv, 0.0, 1.0); }";
    let made = works(&STILL.replace("varying", "out"), modern, Vec::new());
    assert_eq!(made.program.passed, 1);
    assert!(!made.program.cuts);
}

#[test]
fn what_the_language_has_works() {
    let pixels = "\
        precision highp float;
        #define PI 3.14159
        #define sq(x) ((x) * (x))
        const int COUNT = 3;
        const float LIST[COUNT] = float[](0.1, 0.2, 0.3);
        struct Blob { vec3 at; float size; };
        uniform float time;
        uniform vec3 tint;
        uniform mat4 turn;
        uniform vec4 spots[4];
        uniform bool on;
        uniform sampler2D picture;
        varying vec2 vUv;
        float shift = 0.5;
        float noise(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
        float noise(vec3 p) { return noise(p.xy + p.z); }
        void bend(inout vec3 a, const in float by, out float left) { a.xz *= by; left = a.y; }
        float swell(in float x) { x += 1.0; return x; }
        void main() {
            float total = 0.0, other = sq(time);
            for (int i = 0; i < COUNT; i++) {
                if (i == 1) continue;
                total += LIST[i] * noise(vUv * float(i + 1)) + spots[i].w;
            }
            int k = 0;
            do { k++; } while (k < 4);
            while (k > 0) { k--; if (total > 9.0) break; }
            vec3 color = mix(tint, vec3(0.5), vec3(0.2)) * PI;
            color.zy = color.yz + 1.0;
            color.x = on ? color.x : -color.x;
            float left;
            bend(color, 0.5, left);
            color = (turn * vec4(color, 1.0)).xyz * mat3(turn);
            Blob blob = Blob(vec3(1.0), 2.0);
            blob.at.xy += texture2D(picture, vUv).rg;
            color += max(blob.at, 0.0) * smoothstep(0.0, 1.0, blob.size) + mod(color, 2.0);
            if (any(greaterThan(color, vec3(8.0))) || (left < 0.0 && !on) || color == tint) discard;
            else if (noise(color) > 0.99) { color = vec3(1); }
            color += dFdx(vUv.x) + fwidth(vUv.y) + atan(color.y, color.x) + swell(left);
            mat2 half_turn = mat2(cos(time), sin(time), -sin(time), cos(time));
            vec2 place = half_turn * vUv * shift;
            gl_FragColor = vec4(color, clamp(total + other + place.x, 0.0, 1.0));
            gl_FragColor.rgb *= gl_FrontFacing ? 1.0 : 0.5;
        }";
    let made = works(STILL, pixels, vec![picture("picture", None, true)]);
    assert!(made.program.cuts);
    let names: Vec<_> = made
        .values
        .iter()
        .map(|value| value.name.as_str())
        .collect();
    assert_eq!(names, ["time", "spots", "tint", "on", "turn"]);
    let slots: Vec<_> = made.values.iter().map(|value| value.slot).collect();
    assert_eq!(slots, [0, 1, 5, 6, 7]);
    assert!(made.program.code.contains("page_image_4(page_flip("));
    assert_eq!(made.program.images, [(4, "picture".to_string(), false)]);
}

#[test]
fn corners_bring_numbers_of_their_own() {
    let corners = "\
        attribute float strength;
        attribute vec3 way;
        attribute vec2 place;
        attribute vec4 unused;
        varying float vStrength;
        void main() {
            vStrength = strength + place.y;
            vec3 moved = position + way * strength;
            gl_Position = projectionMatrix * viewMatrix * modelMatrix * vec4(moved, 1.0);
        }";
    let pixels = "varying float vStrength; void main() { gl_FragColor = vec4(vStrength); }";
    let made = works(corners, pixels, Vec::new());
    let extras: Vec<_> = (made.extras.iter())
        .map(|(name, at, size)| (name.as_str(), *at, *size))
        .collect();
    assert_eq!(extras, [("strength", 0, 1), ("place", 1, 2), ("way", 4, 3)]);
    assert_eq!(made.program.extras, 2);
}

#[test]
fn mistakes_name_the_line() {
    let wrong = |pixels: &str| match translate(STILL, pixels, Vec::new()) {
        Err(message) => message,
        Ok(_) => panic!("it has a mistake"),
    };
    let message = wrong("void main() {\n  gl_FragColor = vec4(nowhere);\n}");
    assert!(message.contains("`nowhere` is not known"), "{message}");
    assert!(
        message.contains("gl_FragColor = vec4(nowhere);"),
        "{message}"
    );
    assert!(wrong("void main() { gl_FragColor = vec4(1.0) }").contains("`;`"));
    assert!(wrong("float a;").contains("no `main`"));
    assert!(wrong("void main() { vec3 a = vec3(1.0) + vec2(1.0); }").contains("does not fit"));
}
