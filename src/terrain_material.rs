//! Two-layer terrain: meadow albedo blends into the original soil at paths and the beach.
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Meadow {
    #[texture(100)]
    #[sampler(101)]
    pub color: Handle<Image>,
    #[uniform(102)]
    pub tint: Vec4,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    pub path_wear: Handle<Image>,
    #[uniform(105)]
    pub path_bounds: Vec4,
    #[uniform(106)]
    pub paths_enabled: Vec4,
    #[uniform(107)]
    pub paths_enabled_extra: Vec4,
    #[uniform(108)]
    pub paths_enabled_last: f32,
}
impl MaterialExtension for Meadow {
    fn fragment_shader() -> ShaderRef {
        "embedded://hafthi_world/shaders/coastal_ground.wesl".into()
    }
}
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, Meadow>;
pub struct GroundPlugin;
impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .add_systems(Update, sync_path_wear);
    }
}

fn sync_path_wear(
    settlement: Res<crate::simulation::Settlement>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut last: Local<Option<(Vec4, Vec4, f32)>>,
) {
    let active = crate::footpaths::enabled(&settlement);
    let (extra, last_extra) = crate::footpaths::enabled_extra(&settlement);
    let flags = (active, extra, last_extra);
    if *last != Some(flags) {
        for (_, material) in materials.iter_mut() {
            material.extension.paths_enabled = active;
            material.extension.paths_enabled_extra = extra;
            material.extension.paths_enabled_last = last_extra;
        }
        *last = Some(flags);
    }
}
