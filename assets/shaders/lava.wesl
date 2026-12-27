// Two counterflowing bands. The surface stays exactly at the collision plane.
@group(3) @binding(0) var<uniform> clock: vec4<f32>;

fn hash22(p: vec2f) -> vec2f {
    var m = fract(vec3f(p.xyx) * vec3f(0.1031, 0.1030, 0.0973));
    m += dot(m, m.yzx + vec3f(33.33));
    return fract((m.xx + m.yz) * m.zy);
}
fn cells(p:vec2f) -> f32 {
    let base = floor(p);
    let uv = fract(p);
    var d = vec2f(5.);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let g = vec2f(f32(i),f32(j));
            let v = g + 0.18 + 0.64 * hash22(base + g) - uv;
            let r = dot(v,v);
            d = vec2f(min(d.x,r), min(d.y,max(d.x,r)));
        }
    }
    return d.y - d.x;
}
@fragment
fn fragment(@location(0) pos: vec4f) -> @location(0) vec4f {
    let t = clock.x;
    let p = pos.xz * vec2f(0.86,1.12);
    let a = cells(p + vec2f(0.14*t, -0.19*t) + sin(p.yx*2.5+t*0.32)*0.09);
    var b = 0.34;
    if (clock.y < 0.5) { b = cells(p*1.83+vec2f(-0.14*t,0.2*t)); }
    let heat = 1.0-smoothstep(0.0,0.22,a*0.77+b*0.23);
    let cracks = 1.-smoothstep(0.,0.043,min(a,b*1.8));
    return vec4f(mix(vec3f(0.89,0.029,0.003),vec3f(1.,0.38,0.01),heat) + cracks*vec3f(0.12,0.24,0.02),1.);
}
