// Lava that flows below a dark crust. It shines by itself.

value hot: color = #ff7a18;
value crust: color = #2a1a18;
value size: f32 = 2.4 in 0.2..6.0;       // Cracks per meter
value speed: f32 = 0.12 in 0.0..1.0;
value glow: f32 = 2.2 in 0.0..6.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let flat = vec2(at.world.x + at.world.y * 0.7, at.world.z - at.world.y * 0.9) * size;
    let drift = vec2(at.time * speed, at.time * speed * 0.6);
    let bend = vec2(fbm(flat + drift), fbm(flat.yx - drift)) * 1.1;
    let ridge = 1.0 - abs(fbm(flat * 1.3 + bend) * 2.0 - 1.0);
    let open = smoothstep(0.92, 1.0, ridge);
    let warm = smoothstep(0.76, 1.0, ridge);
    out.color = crust.rgb * (0.6 + 0.8 * noise(flat * 7.0));
    out.roughness = mix(0.95, 0.4, open);
    out.glow = hot.rgb * (open * glow + warm * warm * 0.35) + vec3(1.0, 0.7, 0.25) * open * open * glow * 0.5;
    return out;
}
