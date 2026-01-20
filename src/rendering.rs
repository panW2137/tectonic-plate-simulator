// Planet rendering system

use bevy::{
    prelude::*,
    render::{
        mesh::{Indices, Mesh},
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    },
};
use noise::{NoiseFn, Perlin};
use rayon::prelude::*;

use crate::sampling::sample_color;
use crate::settings::PlanetSettings;
use crate::types::*;
use crate::types::{Tile, ViewMode, InterpolationMode, DisplayMode};
use crate::utils::{CUBE_FACES, UNFOLDED_OFFSETS};

/// Marker component for planet face entities
#[derive(Component)]
pub struct PlanetFace;

/// Marker component for overlay entities (dots, arrows)
#[derive(Component)]
pub struct PlanetOverlay;

/// System that regenerates planet meshes and textures when settings change
pub fn planet_regeneration_system(
    mut commands: Commands,
    mut settings: ResMut<PlanetSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    existing_faces: Query<Entity, With<PlanetFace>>,
) {
    if !settings.needs_update {
        return;
    }

    // Despawn existing faces
    for entity in existing_faces.iter() {
        commands.entity(entity).despawn();
    }

    let seed_u64 = crate::generation::parse_seed(&settings.seed);
    let perlin = Perlin::new(seed_u64 as u32);
    let tex_res = settings.tex_res;
    let mesh_res = settings.mesh_res;

    // Always use sphere cache (6 cube faces)
    let expected_cache_size = (6 * tex_res * tex_res) as usize;

    // Populate cache if invalid or size mismatch
    if !settings.cache_valid || settings.sphere_cache.len() != expected_cache_size {
        populate_sphere_cache(&mut settings, &perlin);
    }
    
    // If we only need to update texture (e.g. season change), we can proceed even if cache was valid
    // The texture generation happens inside spawn_* functions which recreate the mesh/material
    // using the (now valid) sphere_cache.

    match settings.view_mode {
        ViewMode::Sphere | ViewMode::Unfolded => {
            spawn_cube_faces(
                &mut commands,
                &settings,
                &mut meshes,
                &mut materials,
                &mut images,
                tex_res,
                mesh_res,
            );
        }
        ViewMode::Mercator => {
            spawn_mercator_map(
                &mut commands,
                &settings,
                &mut meshes,
                &mut materials,
                &mut images,
                tex_res,
            );
        }
    }
    
    settings.needs_update = false;
    settings.texture_valid = true;
}

fn populate_sphere_cache(settings: &mut PlanetSettings, perlin: &Perlin) {
    let tex_res = settings.tex_res;
    
    // Pre-extract read-only data for parallel access
    let gp_positions: Vec<(Vec3, u32)> = settings.geopoints.iter()
        .map(|gp| (gp.position, gp.id))
        .collect();
    let fp_data: Vec<(Vec3, f32, f32, f32, Vec3, Vec3, f32, f32, f32, f32)> = settings.finepoints.iter()
        .map(|fp| (
            fp.position, fp.height, fp.temp_summer, fp.temp_winter, 
            fp.wind_summer, fp.wind_winter, 
            fp.hum_summer, fp.hum_winter, fp.rain_summer, fp.rain_winter
        ))
        .collect();
    
    let interpolation_mode = settings.interpolation_mode;
    let interpolation_intensity = settings.interpolation_intensity;
    let noise_intensity = settings.noise_intensity;

    let faces = CUBE_FACES;

    let pixels_per_face = (tex_res * tex_res) as usize;
    let total_pixels = 6 * pixels_per_face;

    let tiles: Vec<Tile> = (0..total_pixels).into_par_iter().map(|idx| {
        let face_idx = idx / pixels_per_face;
        let pixel_in_face = idx % pixels_per_face;
        let x = (pixel_in_face % tex_res as usize) as u32;
        let y = (pixel_in_face / tex_res as usize) as u32;

        let (normal, axis_a, axis_b) = faces[face_idx];
        let percent = Vec2::new(x as f32, y as f32) / (tex_res - 1) as f32;
        let p = normal + (percent.x - 0.5) * 2.0 * axis_a + (percent.y - 0.5) * 2.0 * axis_b;
        let sphere_p = p.normalize();

        compute_tile_inline(sphere_p, perlin, &gp_positions, &fp_data, interpolation_mode, interpolation_intensity, noise_intensity)
    }).collect();

    settings.sphere_cache = tiles;
    settings.cache_valid = true;
}

#[inline]
fn compute_tile_inline(
    sphere_p: Vec3,
    perlin: &Perlin,
    gp_positions: &[(Vec3, u32)],
    fp_data: &[(Vec3, f32, f32, f32, Vec3, Vec3, f32, f32, f32, f32)],
    interpolation_mode: InterpolationMode,
    interpolation_intensity: f32,
    noise_intensity: f32,
) -> Tile {
    let mut tile = Tile::default();
    
    // 1. Terrain Color (Noise)
    let val = perlin.get([
        sphere_p.x as f64 * 2.0,
        sphere_p.y as f64 * 2.0,
        sphere_p.z as f64 * 2.0,
    ]) as f32;
    let c = (val * 0.5 + 0.5).clamp(0.0, 1.0);
    let g = (c * 255.0) as u8;
    tile.terrain_color = [g, g, g];

    // 2. Nearest Geopoint
    let mut best_dist = f32::MAX;
    let mut best_id = 0;
    for (pos, id) in gp_positions {
        let dist = sphere_p.distance_squared(*pos);
        if dist < best_dist {
            best_dist = dist;
            best_id = *id;
        }
    }
    tile.geopoint_id = Some(best_id);

    // 3. Nearest Finepoints and Interpolated Height
    const K: usize = 9;
    let mut closest_fps = [(f32::MAX, 0usize); K];
    
    for (idx, (pos, ..)) in fp_data.iter().enumerate() {
        let dist = sphere_p.distance_squared(*pos);
        if dist < closest_fps[K-1].0 {
            let mut i = K - 1;
            while i > 0 && dist < closest_fps[i-1].0 {
                closest_fps[i] = closest_fps[i-1];
                i -= 1;
            }
            closest_fps[i] = (dist, idx);
        }
    }
    
    // Interpolation Logic
    let raw_height = fp_data[closest_fps[0].1].1;
    let raw_ts = fp_data[closest_fps[0].1].2;
    let raw_tw = fp_data[closest_fps[0].1].3;
    let raw_ws = fp_data[closest_fps[0].1].4;
    let raw_ww = fp_data[closest_fps[0].1].5;
    let raw_hs = fp_data[closest_fps[0].1].6;
    let raw_hw = fp_data[closest_fps[0].1].7;
    let raw_rs = fp_data[closest_fps[0].1].8;
    let raw_rw = fp_data[closest_fps[0].1].9;
    
    let (
        interpolated_height, interpolated_ts, interpolated_tw, 
        interpolated_ws, interpolated_ww, 
        interpolated_hs, interpolated_hw, 
        interpolated_rs, interpolated_rw
    ) = match interpolation_mode {
        InterpolationMode::None => (raw_height, raw_ts, raw_tw, raw_ws, raw_ww, raw_hs, raw_hw, raw_rs, raw_rw),
        mode => {
            let mut sum_w = 0.0;
            let mut sum_h = 0.0;
            let mut sum_ts = 0.0;
            let mut sum_tw = 0.0;
            let mut sum_ws = Vec3::ZERO;
            let mut sum_ww = Vec3::ZERO;
            let mut sum_hs = 0.0;
            let mut sum_hw = 0.0;
            let mut sum_rs = 0.0;
            let mut sum_rw = 0.0;
            for (d2, idx) in closest_fps {
                if d2 < 1e-6 {
                    sum_h = fp_data[idx].1;
                    sum_ts = fp_data[idx].2;
                    sum_tw = fp_data[idx].3;
                    sum_ws = fp_data[idx].4;
                    sum_ww = fp_data[idx].5;
                    sum_hs = fp_data[idx].6;
                    sum_hw = fp_data[idx].7;
                    sum_rs = fp_data[idx].8;
                    sum_rw = fp_data[idx].9;
                    sum_w = 1.0;
                    break;
                }
                if d2 == f32::MAX { continue; }

                let w = match mode {
                    InterpolationMode::IDWLinear => 1.0 / d2.sqrt(),
                    InterpolationMode::IDWSquared => 1.0 / d2,
                    InterpolationMode::Mean => 1.0,
                    _ => 1.0,
                };
                
                sum_w += w;
                sum_h += fp_data[idx].1 * w;
                sum_ts += fp_data[idx].2 * w;
                sum_tw += fp_data[idx].3 * w;
                sum_ws += fp_data[idx].4 * w;
                sum_ww += fp_data[idx].5 * w;
                sum_hs += fp_data[idx].6 * w;
                sum_hw += fp_data[idx].7 * w;
                sum_rs += fp_data[idx].8 * w;
                sum_rw += fp_data[idx].9 * w;
            }
            if sum_w > 0.0 { 
                (
                    sum_h / sum_w, sum_ts / sum_w, sum_tw / sum_w, 
                    sum_ws / sum_w, sum_ww / sum_w,
                    sum_hs / sum_w, sum_hw / sum_w,
                    sum_rs / sum_w, sum_rw / sum_w
                ) 
            } else { 
                (0.0, 0.0, 0.0, Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0, 0.0) 
            }
        }
    };

    // Blend based on intensity
    tile.height = raw_height + (interpolated_height - raw_height) * interpolation_intensity;
    tile.temp_summer = raw_ts + (interpolated_ts - raw_ts) * interpolation_intensity;
    tile.temp_winter = raw_tw + (interpolated_tw - raw_tw) * interpolation_intensity;
    tile.wind_summer = raw_ws + (interpolated_ws - raw_ws) * interpolation_intensity;
    tile.wind_winter = raw_ww + (interpolated_ww - raw_ww) * interpolation_intensity;
    tile.hum_summer = raw_hs + (interpolated_hs - raw_hs) * interpolation_intensity;
    tile.hum_winter = raw_hw + (interpolated_hw - raw_hw) * interpolation_intensity;
    tile.rain_summer = raw_rs + (interpolated_rs - raw_rs) * interpolation_intensity;
    tile.rain_winter = raw_rw + (interpolated_rw - raw_rw) * interpolation_intensity;
    
    // Add Fractal Noise
    if noise_intensity > 0.0 {
        let noise_val = fbm(sphere_p, perlin, 4, 0.5, 2.0);
        tile.height += noise_val * noise_intensity;
    }

    tile.finepoint_id = Some(closest_fps[0].1 as u32);
    tile
}

// 3D Fractal Brownian Motion noise
fn fbm(p: Vec3, perlin: &Perlin, octaves: usize, persistence: f32, lacunarity: f64) -> f32 {
    let mut total = 0.0;
    let mut frequency = 10.0; // Starting frequency (higher = more detail)
    let mut amplitude = 1.0;
    let mut max_value = 0.0;  // Used for normalizing result to 0.0 - 1.0

    for _ in 0..octaves {
        total += perlin.get([
            p.x as f64 * frequency,
            p.y as f64 * frequency,
            p.z as f64 * frequency,
        ]) as f32 * amplitude;

        max_value += amplitude;
        
        amplitude *= persistence;
        frequency *= lacunarity;
    }

    total / max_value
}

// ... spawn functions ...

fn spawn_cube_faces(
    commands: &mut Commands,
    settings: &PlanetSettings,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    tex_res: u32,
    mesh_res: u32,
) {
    let faces = CUBE_FACES;
    let unfolded_offsets = UNFOLDED_OFFSETS;

    let mut cache_offset = 0;
    let pixels_per_face = (tex_res * tex_res) as usize;

    for (i, (normal, axis_a, axis_b)) in faces.iter().enumerate() {
        let data = generate_cube_face_texture(settings, cache_offset, tex_res, *normal, *axis_a, *axis_b);
        cache_offset += pixels_per_face;

        let texture_handle = create_texture(images, data, tex_res, tex_res);

        let mesh = if settings.view_mode == ViewMode::Sphere {
            create_face_mesh(mesh_res, *normal, *axis_a, *axis_b, true)
        } else {
            create_face_mesh(mesh_res, Vec3::Z, Vec3::X, Vec3::Y, false)
        };

        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(texture_handle),
                unlit: true,
                ..default()
            })),
            Transform::from_translation(if settings.view_mode == ViewMode::Unfolded {
                unfolded_offsets[i]
            } else {
                Vec3::ZERO
            }),
            PlanetFace,
        ));
    }
}

fn generate_cube_face_texture(
    settings: &PlanetSettings,
    cache_start_index: usize,
    tex_res: u32,
    normal: Vec3,
    axis_a: Vec3,
    axis_b: Vec3,
) -> Vec<u8> {
    let mut data = Vec::with_capacity((tex_res * tex_res * 4) as usize);
    let mut cache_idx = cache_start_index;

    for y in 0..tex_res {
        for x in 0..tex_res {
            let percent = Vec2::new(x as f32, y as f32) / (tex_res - 1) as f32;
            let p = normal + (percent.x - 0.5) * 2.0 * axis_a + (percent.y - 0.5) * 2.0 * axis_b;
            let sphere_p = p.normalize();

            let tile = &settings.sphere_cache[cache_idx];
            let color = sample_color(tile, sphere_p, settings); // Updated signature
            data.extend_from_slice(&[color[0], color[1], color[2], 255]);
            cache_idx += 1;
        }
    }
    data
}

fn spawn_mercator_map(
    commands: &mut Commands,
    settings: &PlanetSettings,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    tex_res: u32,
) {
    let width = tex_res * 2;
    let height = tex_res;
    let mut data = Vec::with_capacity((width * height * 4) as usize);

    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / (width - 1) as f32;
            let v = y as f32 / (height - 1) as f32;
            let lon = (u - 0.5) * 2.0 * std::f32::consts::PI;
            let lat = (0.5 - v) * std::f32::consts::PI;
            let sx = lat.cos() * lon.cos();
            let sy = lat.sin();
            let sz = lat.cos() * lon.sin();
            let sphere_p = Vec3::new(sx, sy, sz);

            // Sample from sphere cache
            let tile = sample_sphere_cache(sphere_p, &settings.sphere_cache, tex_res);
            let color = sample_color(&tile, sphere_p, settings);
            data.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }

    let image_handle = create_texture(images, data, width, height);

    commands.spawn((
        Mesh3d(meshes.add(Mesh::from(Rectangle::new(6.28, 3.14)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(image_handle),
            unlit: true,
            ..default()
        })),
        PlanetFace,
    ));
}

/// Sample a tile from the sphere cache given a 3D position on the sphere
pub fn sample_sphere_cache(sphere_p: Vec3, cache: &[Tile], tex_res: u32) -> Tile {
    // Determine which cube face this point is on
    let abs_x = sphere_p.x.abs();
    let abs_y = sphere_p.y.abs();
    let abs_z = sphere_p.z.abs();
    
    let (face_idx, axis_a, axis_b, normal) = if abs_y >= abs_x && abs_y >= abs_z {
        // +Y or -Y face
        if sphere_p.y > 0.0 {
            (0, Vec3::X, Vec3::NEG_Z, Vec3::Y)
        } else {
            (1, Vec3::X, Vec3::Z, Vec3::NEG_Y)
        }
    } else if abs_x >= abs_y && abs_x >= abs_z {
        // +X or -X face
        if sphere_p.x < 0.0 {
            (2, Vec3::Z, Vec3::Y, Vec3::NEG_X)
        } else {
            (3, Vec3::NEG_Z, Vec3::Y, Vec3::X)
        }
    } else {
        // +Z or -Z face
        if sphere_p.z > 0.0 {
            (4, Vec3::X, Vec3::Y, Vec3::Z)
        } else {
            (5, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z)
        }
    };
    
    // Convert face + local UV to tile index
    let offset = face_idx * (tex_res * tex_res) as usize;
    
    // Map sphere point to face local coordinates (-1 to 1)
    let denom = sphere_p.dot(normal);
    let local_p = Vec2::new(
        sphere_p.dot(axis_a) / denom,
        sphere_p.dot(axis_b) / denom,
    );

    let u = (local_p.x + 1.0) * 0.5;
    let v = (local_p.y + 1.0) * 0.5;
    
    let x = (u * (tex_res - 1) as f32).clamp(0.0, (tex_res - 1) as f32) as usize;
    let y = (v * (tex_res - 1) as f32).clamp(0.0, (tex_res - 1) as f32) as usize;
    
    let tile_idx = offset + y * tex_res as usize + x;
    if tile_idx < cache.len() {
        cache[tile_idx]
    } else {
        Tile::default()
    }
}

/// Convert a sphere surface position to the current view position
pub fn sphere_to_view_position(sphere_p: Vec3, view_mode: ViewMode) -> Vec3 {
    match view_mode {
        ViewMode::Sphere => sphere_p * 1.005, // Slight offset for decal effect
        ViewMode::Mercator => {
            let lon = sphere_p.z.atan2(sphere_p.x);
            let lat = sphere_p.y.asin();
            
            // Map to [0, 1] UV
            let u = lon / (2.0 * std::f32::consts::PI) + 0.5;
            let v = 0.5 - lat / std::f32::consts::PI;
            
            // Map to [-PI, PI] x [-PI/2, PI/2] dimensions actually used by plane mesh
            // The plane width is 2*PI, height is PI.
            // u=0 -> -PI, u=1 -> PI
            // v=0 -> PI/2, v=1 -> -PI/2
            
            let x = (u - 0.5) * 2.0 * std::f32::consts::PI;
            let z = 0.005; // Z is depth here
            let y = (0.5 - v) * std::f32::consts::PI;
            
            Vec3::new(x, y, z)
        }
        ViewMode::Unfolded => {
            // Determine face
            let abs_x = sphere_p.x.abs();
            let abs_y = sphere_p.y.abs();
            let abs_z = sphere_p.z.abs();
            
            let (face_idx, axis_a, axis_b, normal) = if abs_y >= abs_x && abs_y >= abs_z {
                 if sphere_p.y > 0.0 { (0, Vec3::X, Vec3::NEG_Z, Vec3::Y) } 
                 else { (1, Vec3::X, Vec3::Z, Vec3::NEG_Y) }
            } else if abs_x >= abs_y && abs_x >= abs_z {
                 if sphere_p.x < 0.0 { (2, Vec3::Z, Vec3::Y, Vec3::NEG_X) }
                 else { (3, Vec3::NEG_Z, Vec3::Y, Vec3::X) }
            } else {
                 if sphere_p.z > 0.0 { (4, Vec3::X, Vec3::Y, Vec3::Z) }
                 else { (5, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z) }
            };

            // Project to face plane (cube projection)
            let denom = sphere_p.dot(normal);
            let p_plane = if denom.abs() > 0.0001 {
                sphere_p / denom
            } else {
                sphere_p
            };

            let local_u = p_plane.dot(axis_a); // range -1 to 1
            let local_v = p_plane.dot(axis_b); // range -1 to 1

            let center = UNFOLDED_OFFSETS[face_idx];
            // Face size is 2.0x2.0 units
            center + Vec3::new(local_u, local_v, 0.005)
        }
    }
}

fn create_texture(images: &mut Assets<Image>, data: Vec<u8>, width: u32, height: u32) -> Handle<Image> {
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        mag_filter: bevy::image::ImageFilterMode::Nearest,
        min_filter: bevy::image::ImageFilterMode::Nearest,
        ..default()
    });
    images.add(image)
}

/// Create a mesh for one face of the cube sphere
pub fn create_face_mesh(
    resolution: u32,
    normal: Vec3,
    axis_a: Vec3,
    axis_b: Vec3,
    spherify: bool,
) -> Mesh {
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for y in 0..resolution {
        for x in 0..resolution {
            let i = x + y * resolution;
            let percent = Vec2::new(x as f32, y as f32) / (resolution - 1) as f32;
            let mut p = normal + (percent.x - 0.5) * 2.0 * axis_a + (percent.y - 0.5) * 2.0 * axis_b;

            if spherify {
                p = p.normalize();
                normals.push(p);
            } else {
                normals.push(normal);
            }

            vertices.push(p);
            uvs.push(percent);

            if x < resolution - 1 && y < resolution - 1 {
                indices.push(i);
                indices.push(i + resolution + 1);
                indices.push(i + resolution);
                indices.push(i);
                indices.push(i + 1);
                indices.push(i + resolution + 1);
            }
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// System to update overlay stickers (points, arrows)
pub fn update_planet_overlays(
    mut commands: Commands,
    settings: Res<PlanetSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing_overlays: Query<Entity, With<PlanetOverlay>>,
) {
    // We only update if settings changed (which covers regeneration and mode simple properties)
    // However, ViewMode change needs to trigger this too.
    // settings.is_changed() covers all of that if they are in PlanetSettings.
    if !settings.is_changed() {
        return;
    }

    // Despawn all existing
    for e in existing_overlays.iter() {
        commands.entity(e).despawn();
    }
    
    // Determine what to spawn based on DisplayMode
    // Geopoints, Finepoints, Plates, Continents, Stress, Weirdness -> Points
    // PlateVelocities -> Arrows
    
    let spawn_geopoints = match settings.display_mode {
        DisplayMode::Geopoints | DisplayMode::PlatesGeopoints | DisplayMode::ContinentsGeopoints => true,
        _ => false,
    };

    let spawn_finepoints = match settings.display_mode {
        DisplayMode::FinepointsParent | DisplayMode::FinepointsUnique | DisplayMode::TectonicStress | DisplayMode::PlatesWeirdness => true,
        _ => false,
    };
    
    let spawn_arrows = settings.display_mode == DisplayMode::PlateVelocities;
    let mut spawn_wind_arrows = settings.climate_mode == ClimateMode::Wind;
    
    // Only spawn arrows if we have valid climate data
    if !settings.has_climate_data {
        spawn_wind_arrows = false;
    }


    if spawn_geopoints {
        let mesh_handle = meshes.add(Mesh::from(Sphere::new(0.01)));
        let mat_handle = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        });
        
        for gp in &settings.geopoints {
            let pos = sphere_to_view_position(gp.position, settings.view_mode);
            commands.spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(mat_handle.clone()),
                Transform::from_translation(pos),
                PlanetOverlay,
            ));
        }
    }

    if spawn_finepoints {
        let mesh_handle = meshes.add(Mesh::from(Sphere::new(0.005)));
        let mat_handle = materials.add(StandardMaterial {
            base_color: Color::BLACK,
            unlit: true,
            ..default()
        });

        // Limit finepoints to avoid lag if too many
        let limit = 10000;
        for (i, fp) in settings.finepoints.iter().enumerate() {
            if i >= limit { break; }
            let pos = sphere_to_view_position(fp.position, settings.view_mode);
            commands.spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(mat_handle.clone()),
                Transform::from_translation(pos),
                PlanetOverlay,
            ));
        }
    }

    if spawn_arrows {
        // Simple arrow: thin cylinder (line) + small sphere at base
        let line_mesh = meshes.add(Mesh::from(Cylinder {
            radius: 0.002,
            half_height: 0.04,
        }));
        
        let circle_mesh = meshes.add(Mesh::from(Sphere::new(0.005)));
        
        let arrow_mat = materials.add(StandardMaterial {
             base_color: Color::BLACK,
             unlit: true, 
             ..default()
        });
        
        // Iterate ALL Finepoints (no stride, no limit)
        for fp in settings.finepoints.iter() {

             let pos = sphere_to_view_position(fp.position, settings.view_mode);
             let vel = fp.velocity;
             let speed = vel.length();
             if speed < 0.001 { continue; }

             if settings.view_mode == ViewMode::Sphere {
                  // Spawn circle at base
                  commands.spawn((
                      Mesh3d(circle_mesh.clone()),
                      MeshMaterial3d(arrow_mat.clone()),
                      Transform::from_translation(pos),
                      PlanetOverlay,
                  ));
                  
                  // Spawn line pointing in velocity direction
                  // Cylinder default is Y-axis, we need to rotate to point along velocity
                  let mut transform = Transform::from_translation(pos);
                  // Move line center forward by half its length
                  transform.translation += vel.normalize() * 0.04;
                  // Rotate to align Y-axis with velocity direction
                  transform.look_to(vel.normalize(), pos.normalize());
                  transform.rotate_local_x(std::f32::consts::FRAC_PI_2); // Cylinder is Y-up, rotate to point forward
                  
                  commands.spawn((
                      Mesh3d(line_mesh.clone()),
                      MeshMaterial3d(arrow_mat.clone()),
                      transform,
                      PlanetOverlay,
                  ));
              } else {
                   // For Mercator/Unfolded, map velocity to view space
                   let next_pos_sphere = (fp.position + vel * 0.1).normalize();
                   let p1 = pos;
                   let p2 = sphere_to_view_position(next_pos_sphere, settings.view_mode);
                   let dir = (p2 - p1).normalize_or_zero();
                   
                   // Spawn circle at base
                   commands.spawn((
                       Mesh3d(circle_mesh.clone()),
                       MeshMaterial3d(arrow_mat.clone()),
                       Transform::from_translation(p1),
                       PlanetOverlay,
                   ));
                   
                   // Spawn line
                   let mut transform = Transform::from_translation(p1 + dir * 0.04);
                   if settings.view_mode == ViewMode::Mercator {
                       transform.look_to(dir, Vec3::Z);
                   } else {
                       transform.look_at(p2, Vec3::Y);
                   }
                   transform.rotate_local_x(std::f32::consts::FRAC_PI_2);

                   commands.spawn((
                      Mesh3d(line_mesh.clone()),
                      MeshMaterial3d(arrow_mat.clone()),
                      transform,
                      PlanetOverlay,
                  ));
              }
         }
    }

    // Wind arrows
    if spawn_wind_arrows && settings.has_climate_data {
        let line_mesh = meshes.add(Mesh::from(Cylinder {
            radius: 0.002,
            half_height: 0.03,
        }));
        
        let circle_mesh = meshes.add(Mesh::from(Sphere::new(0.004)));
        
        let arrow_mat = materials.add(StandardMaterial {
             base_color: Color::srgb(0.2, 0.3, 0.8),
             unlit: true, 
             ..default()
        });
        
        // Limit arrows based on density setting
        // Density 0.0 -> 0 arrows
        // Density 1.0 -> ~5000 arrows (limit to avoid crash/lag)
        let density = settings.wind_arrow_density.clamp(0.001, 1.0);
        let target_count = (5000.0 * density) as usize;
        let step = (settings.finepoints.len() / target_count).max(1);
        
        for (i, fp) in settings.finepoints.iter().enumerate() {
            if i % step != 0 { continue; }
            
            let wind = match settings.season {
                Season::Summer => fp.wind_summer,
                Season::Winter => fp.wind_winter,
            };
            let speed = wind.length();
            if speed < 0.01 { continue; }

            let pos = sphere_to_view_position(fp.position, settings.view_mode);

            if settings.view_mode == ViewMode::Sphere {
                // Spawn circle at base
                commands.spawn((
                    Mesh3d(circle_mesh.clone()),
                    MeshMaterial3d(arrow_mat.clone()),
                    Transform::from_translation(pos),
                    PlanetOverlay,
                ));
                
                // Spawn line pointing in wind direction
                let mut transform = Transform::from_translation(pos);
                transform.translation += wind.normalize() * 0.03;
                transform.look_to(wind.normalize(), fp.position.normalize());
                transform.rotate_local_x(std::f32::consts::FRAC_PI_2);
                
                commands.spawn((
                    Mesh3d(line_mesh.clone()),
                    MeshMaterial3d(arrow_mat.clone()),
                    transform,
                    PlanetOverlay,
                ));
            } else {
                // For Mercator/Unfolded, map wind to view space
                let next_pos_sphere = (fp.position + wind * 0.1).normalize();
                let p1 = pos;
                let p2 = sphere_to_view_position(next_pos_sphere, settings.view_mode);
                let dir = (p2 - p1).normalize_or_zero();
                
                commands.spawn((
                    Mesh3d(circle_mesh.clone()),
                    MeshMaterial3d(arrow_mat.clone()),
                    Transform::from_translation(p1),
                    PlanetOverlay,
                ));
                
                let mut transform = Transform::from_translation(p1 + dir * 0.03);
                if settings.view_mode == ViewMode::Mercator {
                    transform.look_to(dir, Vec3::Z);
                } else {
                    transform.look_at(p2, Vec3::Y);
                }
                transform.rotate_local_x(std::f32::consts::FRAC_PI_2);

                commands.spawn((
                   Mesh3d(line_mesh.clone()),
                   MeshMaterial3d(arrow_mat.clone()),
                   transform,
                   PlanetOverlay,
               ));
            }
        }
    }
}
