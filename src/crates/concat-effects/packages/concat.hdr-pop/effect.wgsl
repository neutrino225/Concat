struct Params { amount: f32 }

// A local tone map: each pixel moved by how far the light around it sits
// from middle grey, so a dark room comes up and a bright sky comes down
// while the detail inside each is kept, then that detail drawn out, a
// little vibrance, and a film curve that rolls the ends off softly.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let a = params.amount / 100.0;
    let around = soften(uv, 16.0);
    var out = c.rgb + vec3<f32>((0.5 - luma(around)) * 0.35 * a);
    out = out + (c.rgb - around) * 0.6 * a;
    out = vibrance(out, 0.5 * a);
    out = film_curve(out, 0.15 * a, 0.2 * a);
    return vec4<f32>(out, c.a);
}
