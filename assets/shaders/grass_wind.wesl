import bevy_pbr::render::forward_io::{Vertex, VertexOutput};
import bevy_pbr::render::mesh_functions::{
    get_world_from_local,
    mesh_normal_local_to_world,
    mesh_position_local_to_world,
};
import bevy_pbr::render::mesh_view_bindings::globals;
import bevy_pbr::render::view_transformations::position_world_to_clip;

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;

    let world_from_local = get_world_from_local(vertex.instance_index);
    var world_pos = mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));

    var height_weight: f32 = 0.0;
    @if(VERTEX_UVS_A)
    {
        height_weight = vertex.uv.y * vertex.uv.y;
    }

    let t = globals.time;
    let phase_a = world_pos.x * 0.52 + world_pos.z * 0.39 + t * 2.20;
    let phase_b = world_pos.x * 1.18 - world_pos.z * 0.95 + t * 3.85;
    let gust = 0.70 + 0.30 * sin(world_pos.x * 0.14 + world_pos.z * 0.11 + t * 0.65);

    let sway_x = (sin(phase_a) * 0.10 + cos(phase_b) * 0.032) * gust * height_weight;
    let sway_z = (cos(phase_a * 0.85) * 0.075 + sin(phase_b * 1.1) * 0.025) * gust * height_weight;

    world_pos.x += sway_x;
    world_pos.z += sway_z;
    world_pos.y -= (abs(sway_x) + abs(sway_z)) * 0.18;

    out.world_position = world_pos;
    out.position = position_world_to_clip(world_pos.xyz);

    @if(VERTEX_NORMALS)
    {
        out.world_normal = mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
    }

    @if(VERTEX_UVS_A)
    {
        out.uv = vertex.uv;
    }

    @if(VERTEX_UVS_B)
    {
        out.uv_b = vertex.uv_b;
    }

    @if(VERTEX_COLORS)
    {
        out.color = vertex.color;
    }

    out.instance_index = vertex.instance_index;
    return out;
}
