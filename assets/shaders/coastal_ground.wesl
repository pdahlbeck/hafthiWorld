import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var meadow_color: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var meadow_sampler: sampler;
struct MeadowTint { value: vec4<f32>, }
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> meadow_tint: MeadowTint;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var path_wear: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var path_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> path_bounds: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<uniform> paths_enabled: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var<uniform> paths_enabled_extra: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var<uniform> paths_enabled_last: f32;

fn hash2(cell: vec2<f32>) -> vec2<f32> {
    return fract(sin(vec2<f32>(dot(cell,vec2<f32>(127.1,311.7)),dot(cell,vec2<f32>(269.5,183.3))))*43758.5453);
}
fn sample_meadow_tile(uv:vec2<f32>, cell:vec2<f32>, dx:vec2<f32>, dy:vec2<f32>) -> vec3<f32> {
    let random=hash2(cell);
    let angle=random.x*6.2831853;
    let rotation=mat2x2<f32>(cos(angle),sin(angle),-sin(angle),cos(angle));
    return textureSampleGrad(meadow_color,meadow_sampler,rotation*uv+random,rotation*dx,rotation*dy).rgb;
}
fn meadow_albedo(uv:vec2<f32>) -> vec3<f32> {
    let cell=floor(uv*0.55);
    let weight=smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(uv*0.55));
    let dx=dpdx(uv);let dy=dpdy(uv);
    let a=sample_meadow_tile(uv,cell,dx,dy);
    let b=sample_meadow_tile(uv,cell+vec2<f32>(1.0,0.0),dx,dy);
    let c=sample_meadow_tile(uv,cell+vec2<f32>(0.0,1.0),dx,dy);
    let d=sample_meadow_tile(uv,cell+vec2<f32>(1.0,1.0),dx,dy);
    return mix(mix(a,b,weight.x),mix(c,d,weight.x),weight.y);
}
fn terrain_noise(p: vec2<f32>) -> f32 {
    let i=floor(p); let f=fract(p); let w=f*f*(3.0-2.0*f);
    return mix(mix(hash2(i).x,hash2(i+vec2<f32>(1.0,0.0)).x,w.x),mix(hash2(i+vec2<f32>(0.0,1.0)).x,hash2(i+vec2<f32>(1.0,1.0)).x,w.x),w.y);
}
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in,front);
    let world = in.world_position.xz;
    let broad = terrain_noise(world*0.13)*0.65 + terrain_noise(world*0.37)*0.35;
    let palette = mix(vec3<f32>(0.085,0.12,0.035),vec3<f32>(0.22,0.25,0.10),smoothstep(0.15,0.85,broad));
    let detail = meadow_albedo(world*0.27);
    let meadow = palette * (vec3<f32>(0.65)+detail*1.8) * in.color.rgb * meadow_tint.value.rgb;
    let soil_lightness=dot(pbr.material.base_color.rgb,vec3<f32>(0.2126,0.7152,0.0722));
    let soil=vec3<f32>(soil_lightness)*vec3<f32>(1.20,1.18,1.14);
    let coverage=clamp(in.color.a+(terrain_noise(world*1.7)-0.5)*0.18,0.0,1.0);
    let wear_uv = (world-path_bounds.xy)*path_bounds.zw;
    let wear = textureSample(path_wear,path_sampler,wear_uv,0);
    let layer1 = textureSample(path_wear,path_sampler,wear_uv,1);
    let layer2 = textureSample(path_wear,path_sampler,wear_uv,2);
    let branch_wear = wear.gba * paths_enabled.xyz;
    let extra = vec4<f32>(layer1.gba, layer2.r) * paths_enabled_extra;
    let previous_imprint = max(max(wear.r, branch_wear.x),max(branch_wear.y,max(branch_wear.z,layer1.r*paths_enabled.w)));
    // Do not stretch the local path mask over the new inland landscape.
    let within_path_bounds = world.y >= -80.0;
    let local_imprint = select(0.0,max(previous_imprint,max(max(extra.x,extra.y),max(max(extra.z,extra.w),layer2.g*paths_enabled_last))),within_path_bounds);
    // The inland path matches remote_farm::trail_x; grass softens its edges
    // and the apron continues to the door instead of ending in a square strip.
    let z = max(world.y,-215.0) + 215.0;
    let trail_x = 11.0 + 6.0*sin(z*0.038) + 2.0*sin(z*0.083);
    let trail_width = 0.48 + 0.14*sin(world.y*0.61) + (terrain_noise(world*4.5)-0.5)*0.24;
    let inland_wear = (1.0-smoothstep(trail_width*0.55,trail_width+0.20,abs(world.x-trail_x)))
        * smoothstep(-217.5,-216.7,world.y) * (1.0-smoothstep(-84.0,-80.0,world.y));
    // Western spur from the same existing inland track to Alva.
    let branch_t = clamp((-175.0-world.y)/104.0,0.0,1.0);
    let branch_start = 11.0+6.0*sin(40.0*0.038)+2.0*sin(40.0*0.083);
    let branch_x = mix(branch_start,-35.0,branch_t)
        +2.5*sin(branch_t*6.2831853)*sin(branch_t*3.14159265);
    let alva_wear = (1.0-smoothstep(trail_width*0.55,trail_width+0.20,abs(world.x-branch_x)))
        *smoothstep(-281.5,-280.5,world.y)*(1.0-smoothstep(-175.0,-174.0,world.y));
    let imprint = max(local_imprint,max(inland_wear,alva_wear)*0.92);
    let grit = terrain_noise(world*13.0);
    let tamped = terrain_noise(world*2.7)*0.72 + grit*0.28;
    let earth = mix(vec3<f32>(0.122,0.091,0.051),vec3<f32>(0.263,0.196,0.117),tamped);
    let clast = smoothstep(0.82,0.97,grit) * (0.25 + 0.75*terrain_noise(world*4.8));
    let track = mix(earth,vec3<f32>(0.32,0.30,0.24),clast);
    let ground = mix(soil*0.80,meadow,coverage);
    pbr.material.base_color = vec4<f32>(mix(ground,track,imprint*0.96),1.0);
    let micro=world*22.0;
    let slope=vec2<f32>(terrain_noise(micro+vec2<f32>(0.15,0.0))-terrain_noise(micro-vec2<f32>(0.15,0.0)),terrain_noise(micro+vec2<f32>(0.0,0.15))-terrain_noise(micro-vec2<f32>(0.0,0.15)));
    let footprint=max(length(dpdx(world)),length(dpdy(world)));
    let detail_fade=1.0-smoothstep(0.025,0.16,footprint);
    pbr.N=normalize(pbr.N+vec3<f32>(-slope.x,0.0,-slope.y)*0.8*detail_fade);
    pbr.material.perceptual_roughness=0.96;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr,out.color);
    return out;
}
