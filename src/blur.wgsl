// Dual filter blur, after Marius Bjorge, "Bandwidth-Efficient Rendering", SIGGRAPH 2015:
// five taps on the way down to half size, eight on the way up. All positions are in texels of the
// texture read, because the textures are larger than the part in use.

struct Step {
    // Added to the source position. Only the first step down needs it: it reads the window.
    offset: vec2<f32>,
    // How much of `src` against `base`. 1 except on the deepest step up.
    share: f32,
    // 1 where `src` holds encoded sRGB. The textures of the glass hold linear light.
    encoded: f32,
    // Texel centres that may be read. What lies outside is stale or belongs to no one.
    lo: vec2<f32>,
    hi: vec2<f32>,
    // For `detail`: pixels from one place to the next, and from one end of a pair to the other.
    every: f32,
    apart: f32,
}

@group(0) @binding(0) var<uniform> pass_: Step;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var base: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(p * 2.0 - 1.0, 0.0, 1.0);
}

// Premultiplied, with the alpha of what is behind: on the surface of a page that fades there may be
// nothing in places.
fn tap(at: vec2<f32>) -> vec4<f32> {
    let p = clamp(at, pass_.lo, pass_.hi) / vec2<f32>(textureDimensions(src));
    let s = textureSampleLevel(src, smp, p, 0.0);
    if (pass_.encoded < 0.5) { return s; }
    // The window multiplied the encoded colour by the alpha. Light is what the colour itself stands for.
    let c = s.rgb / max(s.a, 1e-3);
    return vec4(select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045)) * s.a, s.a);
}

@fragment fn down(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy * 2.0 + pass_.offset;
    let around = tap(p + vec2(-1.0, -1.0)) + tap(p + vec2(1.0, -1.0))
        + tap(p + vec2(-1.0, 1.0)) + tap(p + vec2(1.0, 1.0));
    return (tap(p) * 4.0 + around) / 8.0;
}

@fragment fn up(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy * 0.5;
    let far = tap(p + vec2(-1.0, 0.0)) + tap(p + vec2(1.0, 0.0))
        + tap(p + vec2(0.0, -1.0)) + tap(p + vec2(0.0, 1.0));
    let near = tap(p + vec2(-0.5, -0.5)) + tap(p + vec2(0.5, -0.5))
        + tap(p + vec2(-0.5, 0.5)) + tap(p + vec2(0.5, 0.5));
    let soft = (far + near * 2.0) / 12.0;
    // Every step but the deepest: `base` is as large as the target, and would be read for nothing.
    if (pass_.share >= 1.0) { return soft; }
    let sharp = textureLoad(base, vec2<i32>(pos.xy), 0);
    return mix(sharp, soft, pass_.share);
}

// Encoded brightness of the window.
fn level_of(at: vec2<f32>) -> f32 {
    let p = clamp(at, pass_.lo, pass_.hi) / vec2<f32>(textureDimensions(src));
    let c = textureSampleLevel(src, smp, p, 0.0).rgb;
    let e = select(1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
    return dot(select(e, c, pass_.encoded > 0.5), vec3(0.2126, 0.7152, 0.0722));
}

// How much detail the window has: the mean difference of a pair of places, one down and across from
// the other. A texel stands for 8 by 8 pairs. No pixel is left out, or a text that scrolls would beat
// with the places. The second number is the share of the pairs that lie in the window.
@fragment fn detail(@builtin(position) pos: vec4<f32>) -> @location(0) vec2<f32> {
    var sum = vec2(0.0);
    for (var i = 0u; i < 64u; i++) {
        let place = floor(pos.xy) * 8.0 + vec2<f32>(f32(i & 7u), f32(i >> 3u)) + 0.5;
        let p = pass_.offset + place * pass_.every;
        if (any(p < pass_.lo) || any(p > pass_.hi)) { continue; }
        sum += vec2(abs(level_of(p) - level_of(p + pass_.apart)), 1.0);
    }
    return sum / 64.0;
}
