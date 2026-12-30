// WAV-01 visual interpolation at z = (row + 1/2) * 20 mm. The two
// independent probe windows remain entirely in the f64 simulation.
struct Sample { source: vec4f, clock: vec4f }
@group(0) @binding(0) var<uniform> state: Sample;
@group(0) @binding(1) var<storage, read_write> words: array<u32>;
const tau = 6.28318530718;
fn surface(x: f32, z: f32, side: u32) -> vec4f {
    let r = vec2f(distance(vec2f(x-state.source.y,z),vec2f(0.)),
                  distance(vec2f(x-state.source.z,z),vec2f(0.)));
    let amplitude = sqrt(vec2f(0.30)/r);
    let phase = tau*r/0.12 + vec2f(0.,state.source.x);
    let a = amplitude*cos(phase-state.clock.x*tau*3.6);
    var y = (a.x+a.y)*0.07;
    if state.source.w==1. {
        y = select(a.x*0.07+0.23,a.y*0.07-0.22,side==1u);
    } else if state.source.w==2. {
        y = 0.07*sqrt(max(0.,dot(amplitude,amplitude)+2.*amplitude.x*amplitude.y*cos(phase.x-phase.y)));
    }
    let v = vec3f(x*2.2,y,1.6*z-0.43);
    let p = vec3f(v.x,v.y*cos(0.51)-v.z*sin(0.51),v.z*cos(0.51)+v.y*sin(0.51));
    let t = state.clock.y;
    let q = vec3f(p.x*cos(t)+p.z*sin(t),p.y,p.z*cos(t)-p.x*sin(t));
    return vec4f(vec3f(-0.46,0.08,-0.08)+0.88*q,min(r.x,r.y));
}
@compute @workgroup_size(64)
fn sample_field(@builtin(global_invocation_id) id: vec3u) {
    let i=id.x;
    let rows=select(840u,1680u,state.source.w==1.);
    if i>=rows {return;}
    let side=i/840u;
    let z=(f32((i%840u)/30u)+0.5)*0.02;
    let x=(f32(i%30u)-15.)*0.025;
    let a=surface(x,z,side);
    let b=surface(x+0.025,z,side);
    let shade=select(0x00a58e33u,select(0x00be864cu,0x00805baau,side==1u),state.source.w==1.);
    let edge=vec3f(0.,0.002,0.);
    let strip=array<vec3f,6>(a.xyz-edge,a.xyz+edge,b.xyz-edge,b.xyz-edge,a.xyz+edge,b.xyz+edge);
    for(var j=0u;j<6u;j++){
        let vertex=select(vec3f(0.),strip[j],min(a.w,b.w)>=0.06);
        let base=(i*6u+j)*5u;
        words[base]=bitcast<u32>(vertex.x);
        words[base+1u]=bitcast<u32>(vertex.y);
        words[base+2u]=bitcast<u32>(vertex.z);
        words[base+3u]=shade;
        words[base+4u]=0u;
    }
}
