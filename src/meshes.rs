use bevy::prelude::*;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::asset::RenderAssetUsages;
use std::f32::consts::{PI, TAU};

/// Ketinggian kontur tanah hutan (rata di sekitar rumah dinas, berbukit alami di luar).
pub fn terrain_height_at(x: f32, z: f32) -> f32 {
    let dx = (x.abs() - 6.6).max(0.0);
    let dz = (z.abs() - 7.2).max(0.0);
    let house_dist = (dx * dx + dz * dz).sqrt();
    let flat_blend = smoothstep(0.0, 5.5, house_dist);

    // Ratakan kontur tanah di sepanjang jalur jalan raya aspal (z in [74.3, 84.7])
    let highway_dist = ((z - 79.5).abs() - 5.2).max(0.0);
    let highway_blend = smoothstep(0.0, 4.5, highway_dist);

    let path_factor = if x.abs() < 2.2 { 0.45 } else { 1.0 };

    let organic_fbm = crate::noise_util::fbm_2d(
        Vec2::new(x * 0.032, z * 0.032),
        Vec2::new(11.4, -7.2),
        3,
        2.05,
        0.5,
    );
    let rolling_hills = organic_fbm * 3.45
        + (x * 0.075).sin() * (z * 0.068).cos() * 0.85;

    let micro_undulation = crate::noise_util::fbm_2d(
        Vec2::new(x * 0.19, z * 0.19),
        Vec2::new(-3.7, 19.1),
        2,
        2.1,
        0.48,
    ) * 0.18;

    flat_blend * highway_blend * (rolling_hills * path_factor + micro_undulation)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ketinggian medan Chapter 2: Hutan Larangan (lembah jalur setapak, tebing curam, & pelataran gua).
pub fn ch2_terrain_height_at(x: f32, z: f32) -> f32 {
    // Pelataran mulut gua & lantai gua datar (z >= 38, |x| <= 6.5)
    let cave_blend = smoothstep(34.0, 42.0, z) * (1.0 - smoothstep(5.2, 8.5, x.abs()));
    // Kamp pembalak datar di (-7.5, -4.0)
    let camp_dist = ((x + 7.5).powi(2) + (z + 4.0).powi(2)).sqrt();
    let camp_flat = 1.0 - smoothstep(2.5, 6.0, camp_dist);

    let path_factor = if x.abs() < 2.2 { 0.32 } else { 1.0 };
    let ch2_fbm = crate::noise_util::fbm_2d(
        Vec2::new(x * 0.042, z * 0.042),
        Vec2::new(43.2, 18.6),
        3,
        2.0,
        0.5,
    );
    let valley_hills = (ch2_fbm * 2.25 + (x * 0.09).sin() * (z * 0.08).cos() * 0.45)
        * path_factor
        * (1.0 - camp_flat * 0.75)
        * (1.0 - cave_blend * 0.9);

    // Tebing curam di sisi kiri & kanan lembah
    let side_cliff = smoothstep(20.0, 35.0, x.abs()) * 9.5;
    // Dinding gunung di sekitar mulut gua (z > 39, |x| > 5.8)
    let cave_mountain = smoothstep(38.0, 46.0, z) * smoothstep(5.5, 16.0, x.abs()) * 10.5;
    // Tebing penutup di belakang awal jalur (z < -42)
    let back_cliff = smoothstep(-42.0, -54.0, z) * 8.0;

    let cliff_noise = crate::noise_util::ridge_2d(Vec2::new(x * 0.085, z * 0.085), Vec2::new(71.5, -29.3)) * 1.15;
    let cliff_total = (side_cliff.max(cave_mountain).max(back_cliff)) * (1.0 - cave_blend);

    valley_hills + cliff_total + (if cliff_total > 0.5 { cliff_noise } else { 0.0 })
}

/// Mesh medan Chapter 2: Hutan Larangan (lembah berlumut, jalur tanah, & tebing batu gelap).
pub fn build_ch2_terrain_mesh(half_extent: f32, subdivisions: u32) -> Mesh {
    let verts_per_side = subdivisions + 1;
    let total = (verts_per_side * verts_per_side) as usize;
    let mut positions = Vec::with_capacity(total);
    let mut normals = Vec::with_capacity(total);
    let mut uvs = Vec::with_capacity(total);
    let mut colors = Vec::with_capacity(total);

    let step = (half_extent * 2.0) / subdivisions as f32;
    let eps = 0.28;

    for iz in 0..verts_per_side {
        let z = -half_extent + iz as f32 * step;
        for ix in 0..verts_per_side {
            let x = -half_extent + ix as f32 * step;
            let y = ch2_terrain_height_at(x, z);

            let hl = ch2_terrain_height_at(x - eps, z);
            let hr = ch2_terrain_height_at(x + eps, z);
            let hd = ch2_terrain_height_at(x, z - eps);
            let hu = ch2_terrain_height_at(x, z + eps);
            let n = Vec3::new(hl - hr, 2.0 * eps, hd - hu).normalize();

            let trail = (1.0 - smoothstep(1.8, 3.0, x.abs()))
                * smoothstep(-40.0, -35.0, z)
                * (1.0 - smoothstep(42.0, 48.0, z));
            let rock_tint = smoothstep(2.6, 5.5, y);
            let cave_floor = smoothstep(40.0, 46.0, z) * (1.0 - smoothstep(5.0, 7.5, x.abs()));

            let moss_col = Vec3::new(0.46, 0.58, 0.42);
            let trail_col = Vec3::new(0.66, 0.54, 0.40);
            let cliff_col = Vec3::new(0.32, 0.33, 0.35);
            let cave_col = Vec3::new(0.24, 0.24, 0.26);

            let tint = moss_col
                .lerp(trail_col, trail)
                .lerp(cliff_col, rock_tint)
                .lerp(cave_col, cave_floor);

            positions.push([x, y, z]);
            normals.push([n.x, n.y, n.z]);
            uvs.push([x * 0.24, z * 0.24]);
            colors.push([tint.x, tint.y, tint.z, 1.0]);
        }
    }

    let mut indices = Vec::with_capacity((subdivisions * subdivisions * 6) as usize);
    for iz in 0..subdivisions {
        for ix in 0..subdivisions {
            let i0 = iz * verts_per_side + ix;
            let i1 = i0 + 1;
            let i2 = i0 + verts_per_side;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    finalize_mesh(positions, normals, uvs, colors, indices)
}


fn finalize_mesh(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    let _ = mesh.generate_tangents();
    mesh
}

/// Mesh medan hutan berbukit dengan vertex color jalur tanah vs lumut.
pub fn build_terrain_mesh(
    half_extent: f32,
    subdivisions: u32,
    path_start_z: f32,
    path_end_z: f32,
) -> Mesh {
    let verts_per_side = subdivisions + 1;
    let total = (verts_per_side * verts_per_side) as usize;
    let mut positions = Vec::with_capacity(total);
    let mut normals = Vec::with_capacity(total);
    let mut uvs = Vec::with_capacity(total);
    let mut colors = Vec::with_capacity(total);

    let step = (half_extent * 2.0) / subdivisions as f32;
    let eps = 0.25;

    for iz in 0..verts_per_side {
        let z = -half_extent + iz as f32 * step;
        for ix in 0..verts_per_side {
            let x = -half_extent + ix as f32 * step;
            let y = terrain_height_at(x, z);

            let hl = terrain_height_at(x - eps, z);
            let hr = terrain_height_at(x + eps, z);
            let hd = terrain_height_at(x, z - eps);
            let hu = terrain_height_at(x, z + eps);
            let n = Vec3::new(hl - hr, 2.0 * eps, hd - hu).normalize();

            let front_path = (1.0 - smoothstep(2.5, 3.6, x.abs()))
                * smoothstep(path_start_z - 2.0, path_start_z + 0.5, z)
                * (1.0 - smoothstep(path_end_z - 1.5, path_end_z + 1.5, z));
            let rear_track =
                (1.0 - smoothstep(1.95, 2.8, x.abs())) * (1.0 - smoothstep(5.5, 8.5, z.abs()));
            let path_amount = front_path.max(rear_track);
            // Organic moss patches & damp dark soil outside dirt trails (zero extra draw calls)
            let moss_noise = 0.5
                + 0.5
                    * crate::noise_util::fbm_2d(
                        Vec2::new(x * 0.14, z * 0.14),
                        Vec2::new(7.3, -4.1),
                        3,
                        2.0,
                        0.5,
                    );
            let damp_noise = 0.5
                + 0.5
                    * crate::noise_util::fbm_2d(
                        Vec2::new(x * 0.08, z * 0.08),
                        Vec2::new(-11.2, 9.4),
                        2,
                        2.0,
                        0.5,
                    );
            let moss_mask = smoothstep(0.44, 0.70, moss_noise) * (1.0 - path_amount);
            let damp_mask = smoothstep(0.50, 0.76, damp_noise) * (1.0 - path_amount * 0.65);

            let base_tint = Vec3::new(0.62, 0.66, 0.54);
            let moss_tint = Vec3::new(0.28, 0.54, 0.25);
            let damp_tint = Vec3::new(0.36, 0.34, 0.28);
            let muddy_tint = Vec3::new(0.76, 0.64, 0.48);
            let rut_distance = (x.abs() - 1.18).abs();
            let rut_amount = (1.0 - smoothstep(0.18, 0.48, rut_distance)) * front_path;
            let tint = base_tint
                .lerp(moss_tint, moss_mask * 0.82)
                .lerp(damp_tint, damp_mask * 0.45)
                .lerp(muddy_tint, path_amount)
                .lerp(Vec3::new(0.48, 0.38, 0.28), rut_amount);

            positions.push([x, y, z]);
            normals.push(n.to_array());
            uvs.push([x * 0.42, z * 0.42]);
            colors.push([tint.x, tint.y, tint.z, 1.0]);
        }
    }

    let mut indices = Vec::with_capacity((subdivisions * subdivisions * 6) as usize);
    for iz in 0..subdivisions {
        for ix in 0..subdivisions {
            let i0 = iz * verts_per_side + ix;
            let i1 = i0 + 1;
            let i2 = i0 + verts_per_side;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    finalize_mesh(positions, normals, uvs, colors, indices)
}

pub fn push_beveled_box(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    center: Vec3,
    size: Vec3,
    uv_scale: f32,
    color: [f32; 4],
) {
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;

    let faces: [([f32; 3], [[f32; 3]; 4], (f32, f32)); 6] = [
        (
            [0.0, 0.0, 1.0],
            [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]],
            (size.x, size.y),
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [hx, -hy, -hz],
                [-hx, -hy, -hz],
                [-hx, hy, -hz],
                [hx, hy, -hz],
            ],
            (size.x, size.y),
        ),
        (
            [1.0, 0.0, 0.0],
            [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]],
            (size.z, size.y),
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-hx, -hy, -hz],
                [-hx, -hy, hz],
                [-hx, hy, hz],
                [-hx, hy, -hz],
            ],
            (size.z, size.y),
        ),
        (
            [0.0, 1.0, 0.0],
            [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]],
            (size.x, size.z),
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-hx, -hy, -hz],
                [hx, -hy, -hz],
                [hx, -hy, hz],
                [-hx, -hy, hz],
            ],
            (size.x, size.z),
        ),
    ];

    for (norm, corners, (uw, vh)) in faces {
        let base = positions.len() as u32;
        let face_uvs = [
            [0.0, vh * uv_scale],
            [uw * uv_scale, vh * uv_scale],
            [uw * uv_scale, 0.0],
            [0.0, 0.0],
        ];
        for (i, c) in corners.iter().enumerate() {
            positions.push([center.x + c[0], center.y + c[1], center.z + c[2]]);
            normals.push(norm);
            uvs.push(face_uvs[i]);
            colors.push(color);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

pub fn push_cylinder(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    p0: Vec3,
    p1: Vec3,
    r0: f32,
    r1: f32,
    segments: u32,
    color: [f32; 4],
) {
    let axis = p1 - p0;
    let len = axis.length().max(0.0001);
    let dir = axis / len;
    let ref_up = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let tangent = dir.cross(ref_up).normalize();
    let bitangent = dir.cross(tangent).normalize();

    let base = positions.len() as u32;
    for i in 0..=segments {
        let frac = i as f32 / segments as f32;
        let ang = frac * TAU;
        let radial = tangent * ang.cos() + bitangent * ang.sin();
        let n = radial.normalize();

        let v0 = p0 + radial * r0;
        let v1 = p1 + radial * r1;

        positions.push(v0.to_array());
        normals.push(n.to_array());
        uvs.push([frac * 2.0, 0.0]);
        colors.push(color);

        positions.push(v1.to_array());
        normals.push(n.to_array());
        uvs.push([frac * 2.0, len * 2.0]);
        colors.push(color);
    }

    for i in 0..segments {
        let a = base + i * 2;
        let b = a + 1;
        let c = a + 2;
        let d = a + 3;
        indices.extend_from_slice(&[a, c, b, b, c, d]);
    }
}

/// Daun pintu kayu jati berpanel klasik (pivot engsel berada di x = 0, y = 0..height).
pub fn build_paneled_door_leaf_mesh(width: f32, height: f32, thickness: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let stile_w = 0.16;
    let inner_w = width - stile_w * 2.0;
    let cx = width * 0.5;

    push_beveled_box(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(stile_w * 0.5, height * 0.5, 0.0),
        Vec3::new(stile_w, height, thickness),
        1.2,
        [1.0, 1.0, 1.0, 1.0],
    );
    push_beveled_box(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(width - stile_w * 0.5, height * 0.5, 0.0),
        Vec3::new(stile_w, height, thickness),
        1.2,
        [1.0, 1.0, 1.0, 1.0],
    );

    for (ry, rh) in [(0.11, 0.22), (height * 0.46, 0.18), (height - 0.11, 0.22)] {
        push_beveled_box(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(cx, ry, 0.0),
            Vec3::new(inner_w, rh, thickness),
            1.2,
            [0.96, 0.96, 0.96, 1.0],
        );
    }

    for (py, ph) in [
        (height * 0.26, height * 0.28),
        (height * 0.70, height * 0.34),
    ] {
        push_beveled_box(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(cx, py, 0.0),
            Vec3::new(inner_w, ph, thickness * 0.46),
            1.4,
            [0.84, 0.84, 0.84, 1.0],
        );
        push_beveled_box(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(cx, py, 0.0),
            Vec3::new(inner_w - 0.12, ph - 0.12, thickness * 0.72),
            1.4,
            [0.94, 0.94, 0.94, 1.0],
        );
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Gagang pintu kuningan L-curve + pelat kunci (dipasang di pivot gagang x=0, y=0, z=0).
pub fn build_door_handle_mesh(door_thickness: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let half_t = door_thickness * 0.5;
    for side in [-1.0f32, 1.0f32] {
        push_beveled_box(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.0, -0.045, side * (half_t + 0.004)),
            Vec3::new(0.046, 0.165, 0.008),
            4.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.0, 0.0, side * half_t),
            Vec3::new(0.0, 0.0, side * (half_t + 0.055)),
            0.011,
            0.010,
            12,
            [1.0, 1.0, 1.0, 1.0],
        );
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.008, 0.0, side * (half_t + 0.055)),
            Vec3::new(-0.115, -0.004, side * (half_t + 0.058)),
            0.011,
            0.008,
            12,
            [1.0, 1.0, 1.0, 1.0],
        );
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Batang pohon organik dengan akar melebar di bawah, lekukan alami, & cabang utama.
pub fn build_organic_tree_trunk_mesh(height: f32, base_radius: f32, bend: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let rings = 14u32;
    let sides = 16u32;

    for ir in 0..=rings {
        let t = ir as f32 / rings as f32;
        let y = t * height;
        let root_flare = (1.0 - t).powi(4) * base_radius * 0.72;
        let r = base_radius * (1.0 - t * 0.72) + root_flare;
        let offset_x = (t * PI).sin() * bend;
        let offset_z = (t * PI * 0.8).cos() * bend * 0.35;

        for is in 0..=sides {
            let frac = is as f32 / sides as f32;
            let ang = frac * TAU;
            let buttress = if t < 0.28 {
                1.0 + (ang * 5.0).sin() * 0.22 * (1.0 - t / 0.28)
            } else {
                1.0 + (ang * 3.0 + t * 4.0).sin() * 0.04
            };
            let nx = ang.cos();
            let nz = ang.sin();
            let vx = offset_x + nx * r * buttress;
            let vz = offset_z + nz * r * buttress;

            let shade = 0.42 + t.powf(0.7) * 0.54;
            pos.push([vx, y, vz]);
            norm.push(Vec3::new(nx, 0.12, nz).normalize().to_array());
            uv.push([frac * 2.0, y * 0.65]);
            col.push([shade, shade, shade, 1.0]);
        }
    }

    let stride = sides + 1;
    for ir in 0..rings {
        for is in 0..sides {
            let a = ir * stride + is;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // 3 cabang utama organik pada bagian atas batang
    let branch_specs = [
        (0.58_f32, 0.4_f32, 1.55_f32, 0.38_f32),
        (0.70_f32, 2.5_f32, 1.35_f32, 0.32_f32),
        (0.81_f32, 4.4_f32, 1.15_f32, 0.28_f32),
    ];
    let b_rings = 4u32;
    let b_sides = 7u32;
    for (bt, b_yaw, b_len, r_ratio) in branch_specs {
        let base_v = pos.len() as u32;
        let ox = (bt * PI).sin() * bend;
        let oz = (bt * PI * 0.8).cos() * bend * 0.35;
        let oy = bt * height;
        let dir = Vec3::new(b_yaw.cos(), 0.52, b_yaw.sin()).normalize();
        let side_a = dir.cross(Vec3::Y).normalize_or_zero();
        let side_b = dir.cross(side_a).normalize_or_zero();
        let br0 = base_radius * r_ratio;

        for ir in 0..=b_rings {
            let s = ir as f32 / b_rings as f32;
            let center = Vec3::new(ox, oy, oz) + dir * (b_len * s) + Vec3::Y * (s * s * 0.18);
            let r = br0 * (1.0 - s * 0.72);
            let ao = 0.56 + s * 0.36;
            for is in 0..=b_sides {
                let frac = is as f32 / b_sides as f32;
                let ang = frac * TAU;
                let radial = side_a * ang.cos() + side_b * ang.sin();
                let p = center + radial * r;
                pos.push(p.to_array());
                norm.push(radial.normalize_or_zero().to_array());
                uv.push([frac, s * 1.5]);
                col.push([ao, ao, ao, 1.0]);
            }
        }
        let b_stride = b_sides + 1;
        for ir in 0..b_rings {
            for is in 0..b_sides {
                let a = base_v + ir * b_stride + is;
                let b = a + 1;
                let c = a + b_stride;
                let d = c + 1;
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Tajuk pohon berlapis multi-sudut dengan vertex-baked self-shadowing AO.
pub fn build_organic_canopy_mesh(seed: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    // Tumpukan kartu dedaunan miring multi-sudut di 4 ketinggian mahkota pohon
    let tiers = [
        (0.2_f32, 2.35_f32, 7usize, 0.55_f32),
        (1.2_f32, 2.00_f32, 7usize, 0.72_f32),
        (2.1_f32, 1.55_f32, 6usize, 0.86_f32),
        (2.9_f32, 1.00_f32, 5usize, 0.96_f32),
    ];

    for (ti, &(ty, radius, count, tier_ao)) in tiers.iter().enumerate() {
        for ci in 0..count {
            let phase = (seed as f32 * 0.73) + ti as f32 * 1.9 + ci as f32 * (TAU / count as f32);
            let radial = radius * (0.58 + 0.34 * ((phase * 2.3).sin() * 0.5 + 0.5));
            let cx = phase.cos() * radial * 0.52;
            let cz = phase.sin() * radial * 0.52;
            let cy = ty + (phase * 3.1).cos() * 0.24;

            let card_w = radius * 1.15;
            let card_h = radius * 0.88;
            let yaw = phase + (ci as f32) * 0.45;
            let pitch = 0.28 + 0.22 * (phase * 1.7).sin();

            let right = Vec3::new(yaw.cos(), 0.0, yaw.sin()) * (card_w * 0.5);
            let up = Vec3::new(-yaw.sin() * pitch.sin(), pitch.cos(), yaw.cos() * pitch.sin())
                * (card_h * 0.5);
            let normal = right.cross(up).normalize_or_zero().to_array();

            let base_v = pos.len() as u32;
            let center = Vec3::new(cx, cy, cz);
            let corners = [
                center - right - up,
                center + right - up,
                center + right + up,
                center - right + up,
            ];
            let card_uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

            // Inner self-shadowing (daun dalam lebih gelap daripada mahkota luar)
            let inner_ao = (tier_ao * 0.58).clamp(0.28, 0.92);
            let outer_ao = (tier_ao * 0.98).clamp(0.42, 1.0);
            let cols = [
                [inner_ao * 0.88, inner_ao * 0.94, inner_ao * 0.84, 1.0],
                [inner_ao * 0.92, inner_ao * 0.96, inner_ao * 0.88, 1.0],
                [outer_ao * 0.94, outer_ao, outer_ao * 0.90, 1.0],
                [outer_ao * 0.92, outer_ao * 0.98, outer_ao * 0.88, 1.0],
            ];

            for k in 0..4 {
                pos.push(corners[k].to_array());
                norm.push(normal);
                uv.push(card_uv[k]);
                col.push(cols[k]);
            }
            idx.extend_from_slice(&[
                base_v,
                base_v + 1,
                base_v + 2,
                base_v,
                base_v + 2,
                base_v + 3,
            ]);
        }
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Rumpun rumput / pakis 3D bersilang tidak beraturan.
pub fn build_grass_clump_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let cards = [
        (0.0f32, 0.55f32, 0.48f32, 0.14f32),
        (1.08, 0.50, 0.44, -0.12),
        (2.15, 0.58, 0.52, 0.16),
    ];

    for (ang, w, h, tilt) in cards {
        let base = pos.len() as u32;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let hw = w * 0.5;
        let lean = Vec3::new(-ang.sin() * tilt, 0.0, ang.cos() * tilt);

        let pts = [
            -dir * hw,
            dir * hw,
            dir * hw * 1.15 + Vec3::Y * h + lean,
            -dir * hw * 1.15 + Vec3::Y * h + lean,
        ];
        let card_uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let card_col = [
            [0.52, 0.58, 0.50, 1.0],
            [0.52, 0.58, 0.50, 1.0],
            [0.95, 1.00, 0.92, 1.0],
            [0.95, 1.00, 0.92, 1.0],
        ];
        for i in 0..4 {
            pos.push(pts[i].to_array());
            norm.push([0.0, 1.0, 0.0]);
            uv.push(card_uv[i]);
            col.push(card_col[i]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Batu hutan berlumut dengan faset alami dan baked base AO.
pub fn build_organic_rock_mesh(seed: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let rings = 8u32;
    let segs = 14u32;
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * PI;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = u * TAU;
            let raw = Vec3::new(
                phi.sin() * theta.cos(),
                phi.cos() * 0.68,
                phi.sin() * theta.sin(),
            );
            let disp = 0.76
                + 0.26 * (raw.x * 3.4 + seed).sin() * (raw.z * 3.1 - seed).cos()
                + 0.12 * (raw.y * 5.4 + seed * 2.1).sin()
                + 0.06 * ((raw.x + raw.z) * 7.2 + seed * 1.4).cos();
            let p = raw * disp;
            pos.push(p.to_array());
            norm.push(p.normalize().to_array());
            uv.push([u * 2.0, v * 2.0]);
            let ao = 0.38 + ((p.y + 0.55) / 1.1).clamp(0.0, 1.0) * 0.58;
            col.push([ao, ao * 1.02, ao * 0.96, 1.0]);
        }
    }

    let stride = segs + 1;
    for r in 0..rings {
        for s in 0..segs {
            let a = r * stride + s;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Lengan bawah berseragam + telapak & jari-jari Bima yang terartikulasi alami.
pub fn build_bima_hand_mesh(holding_phone: bool) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let skin = [1.0, 0.98, 0.96, 1.0];
    let knuckle = [0.95, 0.91, 0.88, 1.0];
    let palm_inner = [0.97, 0.94, 0.91, 1.0];

    // Pergelangan tangan silindris proporsional (14 segmen)
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, 0.095),
        Vec3::new(0.0, 0.0, 0.008),
        0.027,
        0.031,
        14,
        skin,
    );

    // Telapak tangan berketebalan natural (~2.8 cm) + pangkal ibu jari (thenar)
    push_beveled_box(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, -0.004, -0.034),
        Vec3::new(0.076, 0.028, 0.084),
        3.0,
        palm_inner,
    );

    if holding_phone {
        // Pangkal ibu jari (thenar eminence) di sisi dalam (+X untuk tangan kiri)
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.026, -0.002, -0.004),
            Vec3::new(0.038, 0.004, -0.034),
            0.015,
            0.012,
            10,
            palm_inner,
        );

        // 4 jari beruas (3 phalanges) melengkung alami menopang & menggenggam bodi HP
        let finger_x = [-0.027_f32, -0.009, 0.009, 0.027];
        let finger_len = [0.056_f32, 0.064, 0.061, 0.048];
        for (fi, (&x_off, &total_len)) in finger_x.iter().zip(finger_len.iter()).enumerate() {
            let r_base = if fi == 3 { 0.0068 } else { 0.0076 };
            let p0 = Vec3::new(x_off, -0.006, -0.072);
            let p1 = Vec3::new(x_off, -0.002, -0.072 - total_len * 0.42);
            let p2 = Vec3::new(x_off * 0.96, 0.008, -0.072 - total_len * 0.76);
            let p3 = Vec3::new(x_off * 0.92, 0.017, -0.072 - total_len);
            push_cylinder(
                &mut pos,
                &mut norm,
                &mut uv,
                &mut col,
                &mut idx,
                p0,
                p1,
                r_base,
                r_base * 0.90,
                10,
                knuckle,
            );
            push_cylinder(
                &mut pos,
                &mut norm,
                &mut uv,
                &mut col,
                &mut idx,
                p1,
                p2,
                r_base * 0.90,
                r_base * 0.80,
                10,
                skin,
            );
            push_cylinder(
                &mut pos,
                &mut norm,
                &mut uv,
                &mut col,
                &mut idx,
                p2,
                p3,
                r_base * 0.80,
                r_base * 0.68,
                10,
                skin,
            );
        }

        // Ibu jari terpisah 2 ruas di sisi dalam menggenggam tepi HP
        let t0 = Vec3::new(0.036, 0.003, -0.026);
        let t1 = Vec3::new(0.046, 0.014, -0.048);
        let t2 = Vec3::new(0.043, 0.020, -0.070);
        push_cylinder(
            &mut pos, &mut norm, &mut uv, &mut col, &mut idx, t0, t1, 0.010, 0.0088, 10, knuckle,
        );
        push_cylinder(
            &mut pos, &mut norm, &mut uv, &mut col, &mut idx, t1, t2, 0.0088, 0.0072, 10, skin,
        );
    } else {
        // Pangkal ibu jari tangan kanan di sisi dalam (-X)
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.022, -0.001, -0.004),
            Vec3::new(0.032, 0.005, -0.030),
            0.015,
            0.012,
            10,
            palm_inner,
        );

        // 4 jari beruas (3 phalanges) melingkari gagang senter secara alami
        let finger_z = [-0.064_f32, -0.046, -0.028, -0.010];
        let finger_scale = [0.96_f32, 1.04, 1.0, 0.86];
        for (&z_off, &s) in finger_z.iter().zip(finger_scale.iter()) {
            let p_knuckle = Vec3::new(-0.032, -0.003, z_off);
            let p_prox = Vec3::new(-0.044 * s, -0.018 * s, z_off);
            let p_mid = Vec3::new(-0.034 * s, -0.034 * s, z_off);
            let p_tip = Vec3::new(-0.014 * s, -0.036 * s, z_off);
            push_cylinder(
                &mut pos, &mut norm, &mut uv, &mut col, &mut idx, p_knuckle, p_prox, 0.0082,
                0.0074, 10, knuckle,
            );
            push_cylinder(
                &mut pos, &mut norm, &mut uv, &mut col, &mut idx, p_prox, p_mid, 0.0074, 0.0065,
                10, skin,
            );
            push_cylinder(
                &mut pos, &mut norm, &mut uv, &mut col, &mut idx, p_mid, p_tip, 0.0065, 0.0054,
                10, skin,
            );
        }

        // Ibu jari terpisah 2 ruas menekan bagian atas bodi senter
        let t0 = Vec3::new(0.028, 0.005, -0.018);
        let t1 = Vec3::new(0.024, 0.018, -0.042);
        let t2 = Vec3::new(0.013, 0.022, -0.064);
        push_cylinder(
            &mut pos, &mut norm, &mut uv, &mut col, &mut idx, t0, t1, 0.010, 0.0088, 10, knuckle,
        );
        push_cylinder(
            &mut pos, &mut norm, &mut uv, &mut col, &mut idx, t1, t2, 0.0088, 0.0072, 10, skin,
        );
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Lengan baju seragam jagawana Polhut hijau-kecokelatan dengan manset kain di pergelangan.
pub fn build_bima_sleeve_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    // Lengan bawah seragam (siku ke pergelangan)
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, -0.036, 0.35),
        Vec3::new(0.0, 0.0, 0.108),
        0.049,
        0.038,
        16,
        [1.0, 1.0, 1.0, 1.0],
    );
    // Manset kain lipat di pergelangan tangan
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, 0.114),
        Vec3::new(0.0, 0.0, 0.082),
        0.041,
        0.039,
        16,
        [0.88, 0.87, 0.82, 1.0],
    );

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Senter lapangan 3D realistis (gagang berulir + kepala reflektor).
pub fn build_flashlight_body_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, 0.06),
        Vec3::new(0.0, 0.0, -0.08),
        0.017,
        0.017,
        16,
        [0.95, 0.95, 0.95, 1.0],
    );
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, -0.02),
        Vec3::new(0.0, 0.0, -0.065),
        0.0185,
        0.0185,
        16,
        [0.72, 0.72, 0.75, 1.0],
    );
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, -0.08),
        Vec3::new(0.0, 0.0, -0.115),
        0.017,
        0.027,
        18,
        [1.0, 1.0, 1.0, 1.0],
    );
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.0, -0.115),
        Vec3::new(0.0, 0.0, -0.145),
        0.027,
        0.028,
        18,
        [0.90, 0.92, 0.95, 1.0],
    );

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Genset diesel portable detail (rangka pipa, mesin, tangki bahan bakar).
pub fn build_detailed_genset_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    push_beveled_box(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.34, 0.0),
        Vec3::new(0.66, 0.38, 0.44),
        2.0,
        [1.0, 1.0, 1.0, 1.0],
    );
    push_beveled_box(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        Vec3::new(0.0, 0.62, 0.0),
        Vec3::new(0.64, 0.14, 0.42),
        2.0,
        [0.92, 0.90, 0.90, 1.0],
    );
    let corners = [
        (-0.38f32, -0.26f32),
        (0.38, -0.26),
        (0.38, 0.26),
        (-0.38, 0.26),
    ];
    for &(cx, cz) in &corners {
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(cx, 0.04, cz),
            Vec3::new(cx, 0.74, cz),
            0.018,
            0.018,
            10,
            [0.42, 0.44, 0.46, 1.0],
        );
    }
    for y_bar in [0.06f32, 0.73] {
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(-0.38, y_bar, -0.26),
            Vec3::new(0.38, y_bar, -0.26),
            0.018,
            0.018,
            10,
            [0.42, 0.44, 0.46, 1.0],
        );
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(-0.38, y_bar, 0.26),
            Vec3::new(0.38, y_bar, 0.26),
            0.018,
            0.018,
            10,
            [0.42, 0.44, 0.46, 1.0],
        );
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(-0.38, y_bar, -0.26),
            Vec3::new(-0.38, y_bar, 0.26),
            0.018,
            0.018,
            10,
            [0.42, 0.44, 0.46, 1.0],
        );
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            Vec3::new(0.38, y_bar, -0.26),
            Vec3::new(0.38, y_bar, 0.26),
            0.018,
            0.018,
            10,
            [0.42, 0.44, 0.46, 1.0],
        );
    }

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Membuat mesh kotak dengan UV world-space seragam agar tekstur plester/kayu tidak melar.
pub fn build_world_uv_box_mesh(size: Vec3, tile_meters: f32) -> Mesh {
    let mut mesh = Mesh::from(Cuboid::from_size(size));
    let scale = tile_meters.max(0.1);
    let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return mesh,
    };
    let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return mesh,
    };
    let mut uvs = Vec::with_capacity(positions.len());
    let mut colors = Vec::with_capacity(positions.len());
    let half_y = (size.y * 0.5).max(0.05);
    for (p, n) in positions.iter().zip(normals.iter()) {
        let (u, v) = if n[0].abs() > 0.5 {
            ((p[2] + size.z * 0.5) / scale, (p[1] + size.y * 0.5) / scale)
        } else if n[1].abs() > 0.5 {
            ((p[0] + size.x * 0.5) / scale, (p[2] + size.z * 0.5) / scale)
        } else {
            ((p[0] + size.x * 0.5) / scale, (p[1] + size.y * 0.5) / scale)
        };
        uvs.push([u, v]);

        // Baked vertex AO di pertemuan dinding-lantai & sudut bawah atap
        let y_norm = (p[1] / half_y).clamp(-1.0, 1.0);
        let ao = if n[1].abs() > 0.5 {
            0.90
        } else if y_norm < -0.5 {
            0.66
        } else if y_norm > 0.5 {
            0.76
        } else {
            0.98
        };
        colors.push([ao, ao, ao * 1.01, 1.0]);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Membuat mesh atap limasan Jawa (4 bidang miring genteng + wuwungan/bubungan + 4 jurai + soffit bawah)
/// dengan UV sejajar kemiringan agar alur genteng mengalir rapi dari bubungan ke tritisan.
pub fn build_limasan_roof_mesh(
    half_x: f32,
    half_z: f32,
    ridge_half_z: f32,
    height: f32,
    tile_meters: f32,
) -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut norm: Vec<[f32; 3]> = Vec::new();
    let mut uv: Vec<[f32; 2]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();

    let scale = tile_meters.max(0.2);
    let bl = Vec3::new(-half_x, 0.0, -half_z);
    let br = Vec3::new(half_x, 0.0, -half_z);
    let fr = Vec3::new(half_x, 0.0, half_z);
    let fl = Vec3::new(-half_x, 0.0, half_z);
    let rb = Vec3::new(0.0, height, -ridge_half_z);
    let rf = Vec3::new(0.0, height, ridge_half_z);

    let mut push_slope_tri = |a: Vec3, b: Vec3, c: Vec3, u_axis: Vec3, v_axis: Vec3, origin: Vec3| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = pos.len() as u32;
        for v in [a, b, c] {
            let rel = v - origin;
            let ao = 0.86 + (v.y / height.max(0.1)).clamp(0.0, 1.0) * 0.14;
            pos.push(v.to_array());
            norm.push(n.to_array());
            uv.push([rel.dot(u_axis) / scale, rel.dot(v_axis) / scale]);
            col.push([ao, ao, ao, 1.0]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2]);
    };

    // 1. Sisi Depan (+Z)
    let front_v = (rf - Vec3::new(0.0, 0.0, half_z)).normalize_or_zero();
    push_slope_tri(fl, fr, rf, Vec3::X, front_v, fl);

    // 2. Sisi Belakang (-Z)
    let back_v = (rb - Vec3::new(0.0, 0.0, -half_z)).normalize_or_zero();
    push_slope_tri(br, bl, rb, -Vec3::X, back_v, br);

    // 3. Sisi Timur (+X) — trapesium
    let east_v = (Vec3::new(0.0, height, 0.0) - Vec3::new(half_x, 0.0, 0.0)).normalize_or_zero();
    push_slope_tri(fr, br, rb, -Vec3::Z, east_v, fr);
    push_slope_tri(fr, rb, rf, -Vec3::Z, east_v, fr);

    // 4. Sisi Barat (-X) — trapesium
    let west_v = (Vec3::new(0.0, height, 0.0) - Vec3::new(-half_x, 0.0, 0.0)).normalize_or_zero();
    push_slope_tri(bl, fl, rf, Vec3::Z, west_v, bl);
    push_slope_tri(bl, rf, rb, Vec3::Z, west_v, bl);

    // 5. Penutup bawah tritisan (soffit) agar tidak berlubang saat dilihat dari bawah
    let soffit_base = pos.len() as u32;
    for v in [fl, bl, br, fr] {
        pos.push(v.to_array());
        norm.push([0.0, -1.0, 0.0]);
        uv.push([v.x / scale, v.z / scale]);
        col.push([0.38, 0.34, 0.30, 1.0]);
    }
    idx.extend_from_slice(&[
        soffit_base,
        soffit_base + 1,
        soffit_base + 2,
        soffit_base,
        soffit_base + 2,
        soffit_base + 3,
    ]);

    // 6. Wuwungan / bubungan atas & 4 jurai miring genteng tanah liat
    let cap_col = [0.88, 0.78, 0.72, 1.0];
    push_cylinder(
        &mut pos,
        &mut norm,
        &mut uv,
        &mut col,
        &mut idx,
        rb + Vec3::new(0.0, 0.04, -0.06),
        rf + Vec3::new(0.0, 0.04, 0.06),
        0.13,
        0.13,
        8,
        cap_col,
    );
    for (top, corner) in [(rb, bl), (rb, br), (rf, fl), (rf, fr)] {
        push_cylinder(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut col,
            &mut idx,
            top + Vec3::Y * 0.03,
            corner + Vec3::Y * 0.03,
            0.10,
            0.10,
            8,
            cap_col,
        );
    }

    finalize_mesh(pos, norm, uv, col, idx)
}
/// Membangun mesh heightmap terrain 3D yang cocok persis dengan fungsi `height_fn` untuk World 3-6.
pub fn build_custom_terrain_mesh(
    half_extent: f32,
    z_center: f32,
    subdivisions: u32,
    height_fn: impl Fn(f32, f32) -> f32,
) -> Mesh {
    let verts_per_side = subdivisions + 1;
    let total = (verts_per_side * verts_per_side) as usize;
    let mut positions = Vec::with_capacity(total);
    let mut normals = Vec::with_capacity(total);
    let mut uvs = Vec::with_capacity(total);

    let step = (half_extent * 2.0) / subdivisions as f32;
    let eps = 0.30;

    for iz in 0..verts_per_side {
        let z = (z_center - half_extent) + iz as f32 * step;
        for ix in 0..verts_per_side {
            let x = -half_extent + ix as f32 * step;
            let y = height_fn(x, z);
            let hl = height_fn(x - eps, z);
            let hr = height_fn(x + eps, z);
            let hd = height_fn(x, z - eps);
            let hu = height_fn(x, z + eps);
            let n = Vec3::new(hl - hr, 2.0 * eps, hd - hu).normalize_or_zero();
            let normal = if n.length_squared() > 0.01 { n } else { Vec3::Y };
            positions.push([x, y, z]);
            normals.push([normal.x, normal.y, normal.z]);
            uvs.push([x * 0.22, z * 0.22]);
        }
    }

    let mut indices = Vec::with_capacity((subdivisions * subdivisions * 6) as usize);
    for iz in 0..subdivisions {
        for ix in 0..subdivisions {
            let i0 = iz * verts_per_side + ix;
            let i1 = i0 + 1;
            let i2 = i0 + verts_per_side;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}


/// Hash noise deterministik cepat untuk deformasi permukaan batu & gua organik.
fn organic_hash3(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let s = seed as f32 * 0.137;
    let a = (x * 1.73 + y * 2.41 + z * 1.19 + s).sin();
    let b = (x * 3.17 - y * 1.93 + z * 2.83 - s * 1.7).cos();
    let c = (x * 5.23 + y * 4.11 - z * 3.71 + s * 0.5).sin();
    a * 0.52 + b * 0.33 + c * 0.15
}

/// Membangun batu alam / tebing karang organik multi-sisi (bukan kubus kotak!) dengan performa ringan.
pub fn build_organic_boulder_mesh(
    radii: Vec3,
    seed: u32,
    rings: u32,
    sectors: u32,
) -> Mesh {
    let rings = rings.max(5);
    let sectors = sectors.max(7);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let nx = sin_phi * theta.cos();
            let ny = cos_phi;
            let nz = sin_phi * theta.sin();

            let n1 = organic_hash3(nx * 1.8, ny * 1.8, nz * 1.8, seed);
            let n2 = organic_hash3(nx * 3.9, ny * 3.9, nz * 3.9, seed.wrapping_add(97));
            let disp = 1.0 + n1 * 0.20 + n2 * 0.08;

            let mut px = nx * radii.x * disp;
            let mut py = ny * radii.y * disp;
            let mut pz = nz * radii.z * disp;
            // Ratakan sedikit alas bawah agar batu menancap mantap di tanah
            if py < -radii.y * 0.55 {
                py = -radii.y * 0.55 + (py + radii.y * 0.55) * 0.25;
            }
            // Sedikit asimetri tebing alami
            px += (ny * 2.1 + seed as f32 * 0.3).sin() * radii.x * 0.07;
            pz += (ny * 1.7 - seed as f32 * 0.4).cos() * radii.z * 0.07;

            positions.push([px, py, pz]);
            uvs.push([u * 2.5, v * 2.0]);
        }
    }

    let stride = sectors + 1;
    for r in 0..rings {
        for s in 0..sectors {
            let i0 = r * stride + s;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

/// Membangun terowongan gua batu kapur melengkung organik (arch alami, bukan balok kotak!).
/// Menghasilkan cangkang gua dua lapis (dinding dalam & lereng luar) agar kokoh dilihat dari luar maupun dalam.
pub fn build_organic_cave_tunnel_mesh(
    length: f32,
    half_width: f32,
    height: f32,
    z_start: f32,
    seed: u32,
    z_segs: u32,
    arch_segs: u32,
    close_far_end: bool,
) -> Mesh {
    let z_segs = z_segs.max(8);
    let arch_segs = arch_segs.max(10);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let eval_arch = |t_z: f32, t_a: f32, outer: bool| -> Vec3 {
        let z = z_start + t_z * length;
        // Sudut arch dari kanan bawah (-0.12 rad) melengkung ke atas (PI/2) hingga kiri bawah (PI + 0.12 rad)
        let angle = -0.34 + t_a * (std::f32::consts::PI + 0.68);
        let wobble_w = 1.0 + (t_z * 9.0 + seed as f32 * 0.2).sin() * 0.10;
        let wobble_h = 1.0 + (t_z * 6.5 - seed as f32 * 0.3).cos() * 0.08;
        // Mulut gua melebar alami & sedikit mengecil ke dalam
        let mouth_flare = if t_z < 0.18 { 1.0 + (0.18 - t_z) * 0.85 } else { 1.0 };
        let far_taper = if close_far_end && t_z > 0.82 {
            1.0 - ((t_z - 0.82) / 0.18) * 0.30
        } else {
            1.0
        };

        let thick = if outer { 2.35 } else { 0.0 };
        let rx = half_width * wobble_w * mouth_flare * far_taper + thick;
        let ry = height * wobble_h * far_taper + thick * 1.15;

        let base_x = angle.cos() * rx;
        let base_y = angle.sin() * ry;

        let n = organic_hash3(base_x * 0.38, base_y * 0.42, z * 0.28, seed);
        let ridge = organic_hash3(base_x * 0.95, base_y * 0.95, z * 0.65, seed + 31);
        let disp = n * 0.62 + ridge * 0.24;

        // Di bagian puncak kubah gua bagian dalam, buat sedikit tonjolan stalaktit kapur alami
        let stalactite = if !outer && angle > 0.9 && angle < 2.25 {
            -((z * 1.45 + angle * 5.2).sin().max(0.0)).powi(3) * 0.65
        } else {
            0.0
        };

        let dir_x = angle.cos();
        let dir_y = angle.sin().max(-0.2);
        Vec3::new(
            base_x + dir_x * disp,
            base_y + dir_y * disp + stalactite,
            z,
        )
    };

    let stride = arch_segs + 1;

    // 1. Lapisan dalam gua (inward-facing winding)
    let inner_base = 0_u32;
    for iz in 0..=z_segs {
        let tz = iz as f32 / z_segs as f32;
        for ia in 0..=arch_segs {
            let ta = ia as f32 / arch_segs as f32;
            let p = eval_arch(tz, ta, false);
            positions.push([p.x, p.y, p.z]);
            uvs.push([ta * 7.5, tz * (length * 0.42)]);
        }
    }
    for iz in 0..z_segs {
        for ia in 0..arch_segs {
            let i0 = inner_base + iz * stride + ia;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            // Winding menghadap ke dalam gua
            indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }

    // 2. Lapisan bukit luar gua (outward-facing winding)
    let outer_base = positions.len() as u32;
    for iz in 0..=z_segs {
        let tz = iz as f32 / z_segs as f32;
        for ia in 0..=arch_segs {
            let ta = ia as f32 / arch_segs as f32;
            let p = eval_arch(tz, ta, true);
            positions.push([p.x, p.y, p.z]);
            uvs.push([ta * 8.5, tz * (length * 0.42)]);
        }
    }
    for iz in 0..z_segs {
        for ia in 0..arch_segs {
            let i0 = outer_base + iz * stride + ia;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            // Winding menghadap ke luar
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    // 3. Bibir mulut gua (menghubungkan inner & outer pada z_start)
    for ia in 0..arch_segs {
        let in0 = inner_base + ia;
        let in1 = in0 + 1;
        let out0 = outer_base + ia;
        let out1 = out0 + 1;
        indices.extend_from_slice(&[out0, in1, in0, out0, out1, in1]);
    }

    // 4. Penutup dinding batu melengkung di ujung gua (jika close_far_end)
    if close_far_end {
        let center_idx = positions.len() as u32;
        positions.push([0.0, height * 0.38, z_start + length + 0.85]);
        uvs.push([0.5, 0.5]);
        let last_row = inner_base + z_segs * stride;
        for ia in 0..arch_segs {
            let a = last_row + ia;
            let b = a + 1;
            indices.extend_from_slice(&[center_idx, b, a]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

/// Membangun atap pelana miring (gable roof) untuk rumah desa & balai desa agar tidak berbentuk kotak datar.
pub fn build_pitched_roof_mesh(width: f32, height: f32, depth: f32) -> Mesh {
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let fl = Vec3::new(-hw, 0.0, -hd);
    let fr = Vec3::new(hw, 0.0, -hd);
    let bl = Vec3::new(-hw, 0.0, hd);
    let br = Vec3::new(hw, 0.0, hd);
    let rf = Vec3::new(0.0, height, -hd);
    let rb = Vec3::new(0.0, height, hd);
    let slope_len = (hw * hw + height * height).sqrt();

    {
        let mut push_quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, u_scale: f32, v_scale: f32| {
            let n = (b - a).cross(c - a).normalize_or_zero();
            let base = positions.len() as u32;
            for (p, uv) in [
                (a, [0.0, 0.0]),
                (b, [u_scale, 0.0]),
                (c, [u_scale, v_scale]),
                (d, [0.0, v_scale]),
            ] {
                positions.push([p.x, p.y, p.z]);
                normals.push([n.x, n.y, n.z]);
                uvs.push(uv);
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        };
        // Bidang miring kiri, kanan, dan plafon bawah atap
        push_quad(bl, fl, rf, rb, depth * 0.45, slope_len * 0.55);
        push_quad(fr, br, rb, rf, depth * 0.45, slope_len * 0.55);
        push_quad(fl, bl, br, fr, width * 0.3, depth * 0.3);
    }

    {
        let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
            let n = (b - a).cross(c - a).normalize_or_zero();
            let base = positions.len() as u32;
            for (p, uv) in [(a, [0.0, 0.0]), (b, [2.0, 0.0]), (c, [1.0, 1.0])] {
                positions.push([p.x, p.y, p.z]);
                normals.push([n.x, n.y, n.z]);
                uvs.push(uv);
            }
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        };
        // Segitiga gavel depan & belakang
        push_tri(fl, fr, rf);
        push_tri(br, bl, rb);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
