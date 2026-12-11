struct Params { boost: f32, saturation: f32 }

// Adaptive saturation first - the duller a colour, the more it gains - then
// an even boost, skin held back from both, then the picture's difference
// from a wide blur of itself, so edges and texture read a little crisper.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let i = params.boost / 100.0;
    let s = params.saturation / 100.0;
    let keep = 1.0 - skin_mask(c.rgb) * 0.5;
    var out = vibrance(c.rgb, i * 1.6);
    out = saturation(out, 1.0 + s * 0.6);
    out = mix(c.rgb, out, keep);
    out = out + (c.rgb - soften(uv, 6.0)) * i * 0.3;
    return vec4<f32>(out, c.a);
}
