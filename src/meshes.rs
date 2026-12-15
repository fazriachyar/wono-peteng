use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use std::f32::consts::{PI, TAU};

/// Ketinggian kontur tanah hutan (rata di sekitar rumah dinas, berbukit alami di luar).
pub fn terrain_height_at(x: f32, z: f32) -> f32 {
    let dx = (x.abs() - 6.6).max(0.0);
    let dz = (z.abs() - 7.2).max(0.0);
    let house_dist = (dx * dx + dz * dz).sqrt();
    let flat_blend = smoothstep(0.0, 5.5, house_dist);

    let path_factor = if x.abs() < 2.2 { 0.45 } else { 1.0 };

    let rolling_hills = (x * 0.075).sin() * (z * 0.068).cos() * 2.15
        + (x * 0.16 + 1.2).cos() * (z * 0.14 - 0.5).sin() * 0.78
        + ((x + z) * 0.045).sin() * 1.45;

    let micro_undulation = (x * 0.45).sin() * (z * 0.42).cos() * 0.12;

    flat_blend * (rolling_hills * path_factor + micro_undulation)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
            let base_tint = Vec3::new(0.72, 0.82, 0.70);
            let muddy_tint = Vec3::new(0.96, 0.82, 0.62);
            let rut_distance = (x.abs() - 1.18).abs();
            let rut_amount = (1.0 - smoothstep(0.18, 0.48, rut_distance)) * front_path;
            let tint = base_tint
                .lerp(muddy_tint, path_amount)
                .lerp(Vec3::new(0.68, 0.54, 0.40), rut_amount);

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

/// Batang pohon organik dengan akar melebar di bawah & lekukan alami.
pub fn build_organic_tree_trunk_mesh(height: f32, base_radius: f32, bend: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let rings = 10u32;
    let sides = 12u32;

    for ir in 0..=rings {
        let t = ir as f32 / rings as f32;
        let y = t * height;
        let root_flare = (1.0 - t).powi(4) * base_radius * 0.65;
        let r = base_radius * (1.0 - t * 0.68) + root_flare;
        let offset_x = (t * PI).sin() * bend;
        let offset_z = (t * PI * 0.8).cos() * bend * 0.35;

        for is in 0..=sides {
            let frac = is as f32 / sides as f32;
            let ang = frac * TAU;
            let buttress = if t < 0.25 {
                1.0 + (ang * 5.0).sin() * 0.18 * (1.0 - t / 0.25)
            } else {
                1.0
            };
            let nx = ang.cos();
            let nz = ang.sin();
            let vx = offset_x + nx * r * buttress;
            let vz = offset_z + nz * r * buttress;

            let shade = 0.68 + t * 0.32;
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

    finalize_mesh(pos, norm, uv, col, idx)
}

/// Tajuk pohon berlapis organik.
pub fn build_organic_canopy_mesh(seed: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let layers = [
        (0.0, 2.4, 1.2, 0.65),
        (1.1, 2.0, 1.1, 0.78),
        (2.1, 1.5, 1.0, 0.90),
        (3.0, 0.9, 0.9, 1.00),
    ];

    for (li, (ly, rad, h, ao)) in layers.iter().enumerate() {
        let base = pos.len() as u32;
        let segs = 12u32;
        pos.push([0.0, ly + h, 0.0]);
        norm.push([0.0, 1.0, 0.0]);
        uv.push([0.5, 1.0]);
        col.push([*ao, *ao, *ao, 1.0]);

        for s in 0..=segs {
            let frac = s as f32 / segs as f32;
            let ang = frac * TAU;
            let jitter = 0.78 + 0.32 * ((ang * 3.0 + seed as f32 + li as f32).sin() * 0.5 + 0.5);
            let r = rad * jitter;
            let droop = ((ang * 5.0 + li as f32).cos()) * 0.22;
            let vx = ang.cos() * r;
            let vz = ang.sin() * r;
            pos.push([vx, ly + droop, vz]);
            norm.push(Vec3::new(ang.cos(), 0.35, ang.sin()).normalize().to_array());
            uv.push([frac * 3.0, 0.0]);
            col.push([ao * 0.78, ao * 0.84, ao * 0.78, 1.0]);
        }

        for s in 0..segs {
            idx.extend_from_slice(&[base, base + 1 + s, base + 2 + s]);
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

/// Batu hutan alami tidak beraturan.
pub fn build_organic_rock_mesh(seed: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();

    let rings = 6u32;
    let segs = 10u32;
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * PI;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = u * TAU;
            let raw = Vec3::new(
                phi.sin() * theta.cos(),
                phi.cos() * 0.72,
                phi.sin() * theta.sin(),
            );
            let disp = 0.78
                + 0.28 * (raw.x * 3.2 + seed).sin() * (raw.z * 2.9 - seed).cos()
                + 0.12 * (raw.y * 5.0 + seed * 2.0).sin();
            let p = raw * disp;
            pos.push(p.to_array());
            norm.push(p.normalize().to_array());
            uv.push([u * 2.0, v * 2.0]);
            let ao = 0.65 + (p.y + 0.5).clamp(0.0, 1.0) * 0.35;
            col.push([ao, ao, ao, 1.0]);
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
    for (p, n) in positions.iter().zip(normals.iter()) {
        let (u, v) = if n[0].abs() > 0.5 {
            ((p[2] + size.z * 0.5) / scale, (p[1] + size.y * 0.5) / scale)
        } else if n[1].abs() > 0.5 {
            ((p[0] + size.x * 0.5) / scale, (p[2] + size.z * 0.5) / scale)
        } else {
            ((p[0] + size.x * 0.5) / scale, (p[1] + size.y * 0.5) / scale)
        };
        uvs.push([u, v]);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}
