// World generation algorithms

use bevy::prelude::*;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::settings::PlanetSettings;
use crate::types::*;

/// Generate all planet data: geopoints, plates, continents, finepoints
pub fn generate_points(settings: &mut PlanetSettings) {
    let seed_u64 = parse_seed(&settings.seed);
    let mut rng = ChaCha8Rng::seed_from_u64(seed_u64);

    generate_geopoints(settings, &mut rng);
    let adjacency = build_gabriel_graph(&settings.geopoints);
    generate_plates(settings, &mut rng);
    assign_plates_to_geopoints(settings, &adjacency, &mut rng);
    recalculate_plate_rotation_axes(settings, &mut rng);
    calculate_geopoint_velocities(settings, &mut rng);
    generate_continents(settings, &adjacency, &mut rng);
    generate_finepoints(settings, &mut rng);
    generate_finepoints(settings, &mut rng);
    calculate_stress_and_elevation(settings);
}

pub fn simulate_climate(settings: &mut PlanetSettings) {
    calculate_climate(settings);
    
    calculate_wind(settings, Season::Summer);
    calculate_wind(settings, Season::Winter);
    
    calculate_moisture(settings, Season::Summer);
    calculate_moisture(settings, Season::Winter);
    
    calculate_biomes(settings);
}


pub fn parse_seed(seed: &str) -> u64 {
    match seed.parse::<u64>() {
        Ok(s) => s,
        Err(_) => {
            use std::hash::Hasher;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            hasher.write(seed.as_bytes());
            hasher.finish()
        }
    }
}

fn generate_geopoints(settings: &mut PlanetSettings, rng: &mut ChaCha8Rng) {
    settings.geopoints.clear();
    for i in 0..settings.num_geopoints {
        let pos = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        )
        .normalize();
        let color = [rng.random(), rng.random(), rng.random()];
        settings.geopoints.push(Geopoint {
            id: i,
            position: pos,
            color,
            plate_id: 0,
            continent_id: None,
            velocity: Vec3::ZERO,
        });
    }
}

fn build_gabriel_graph(geopoints: &[Geopoint]) -> Vec<Vec<usize>> {
    let n = geopoints.len();
    
    // Parallel: for each pair (i, j) where i < j, check if edge is Gabriel
    // Collect all valid edges, then build adjacency
    let edges: Vec<(usize, usize)> = (0..n).into_par_iter().flat_map(|i| {
        let mut local_edges = Vec::new();
        for j in (i + 1)..n {
            let p1 = geopoints[i].position;
            let p2 = geopoints[j].position;
            let center = (p1 + p2) * 0.5;
            let radius_sq = center.distance_squared(p1);

            let mut is_gabriel = true;
            for k in 0..n {
                if k == i || k == j {
                    continue;
                }
                if center.distance_squared(geopoints[k].position) < radius_sq {
                    is_gabriel = false;
                    break;
                }
            }

            if is_gabriel {
                local_edges.push((i, j));
            }
        }
        local_edges
    }).collect();

    // Build adjacency from collected edges
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, j) in edges {
        adjacency[i].push(j);
        adjacency[j].push(i);
    }
    adjacency
}


fn generate_plates(settings: &mut PlanetSettings, rng: &mut ChaCha8Rng) {
    settings.plates.clear();
    for i in 0..settings.num_plates {
        // Generate a random rotation axis through the center of the sphere
        // The plate will rotate around this axis like a rigid body
        let rotation_axis = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        )
        .normalize_or_zero();
        
        settings.plates.push(Plate {
            id: i,
            color: [rng.random(), rng.random(), rng.random()],
            base_direction: Vec3::ZERO, // Unused
            speed: rng.random(),
            rotation_axis,
            variance_intensity: rng.random(), // 0.0 to 1.0
        });
    }
}

fn assign_plates_to_geopoints(
    settings: &mut PlanetSettings,
    adjacency: &[Vec<usize>],
    rng: &mut ChaCha8Rng,
) {
    let n = settings.geopoints.len();
    let mut region_assignments = vec![None; n];
    let mut frontiers: Vec<Vec<usize>> = vec![Vec::new(); settings.num_plates as usize];
    let mut unassigned_count = n;

    // Pick initial seeds
    let mut available_indices: Vec<usize> = (0..n).collect();
    for plate_id in 0..settings.num_plates {
        if available_indices.is_empty() {
            break;
        }
        let pick_idx = rng.random_range(0..available_indices.len());
        let geopoint_idx = available_indices.remove(pick_idx);

        region_assignments[geopoint_idx] = Some(plate_id);
        settings.geopoints[geopoint_idx].plate_id = plate_id;
        unassigned_count -= 1;

        for &neighbor in &adjacency[geopoint_idx] {
            if region_assignments[neighbor].is_none() {
                frontiers[plate_id as usize].push(neighbor);
            }
        }
    }

    // Grow regions
    while unassigned_count > 0 {
        let active_plates: Vec<usize> = (0..settings.num_plates as usize)
            .filter(|&pid| !frontiers[pid].is_empty())
            .collect();

        if active_plates.is_empty() {
            break;
        }

        let plate_idx = active_plates[rng.random_range(0..active_plates.len())];
        let frontier_idx = rng.random_range(0..frontiers[plate_idx].len());
        let node_idx = frontiers[plate_idx][frontier_idx];

        if region_assignments[node_idx].is_none() {
            region_assignments[node_idx] = Some(plate_idx as u32);
            settings.geopoints[node_idx].plate_id = plate_idx as u32;
            unassigned_count -= 1;

            for &neighbor in &adjacency[node_idx] {
                if region_assignments[neighbor].is_none() {
                    frontiers[plate_idx].push(neighbor);
                }
            }
        }
        frontiers[plate_idx].swap_remove(frontier_idx);
    }
}

fn recalculate_plate_rotation_axes(settings: &mut PlanetSettings, rng: &mut ChaCha8Rng) {
    let mut plate_centroids = vec![Vec3::ZERO; settings.num_plates as usize];
    let mut plate_counts = vec![0; settings.num_plates as usize];

    // Calculate centroids
    for gp in &settings.geopoints {
        plate_centroids[gp.plate_id as usize] += gp.position;
        plate_counts[gp.plate_id as usize] += 1;
    }

    for i in 0..settings.num_plates {
        if plate_counts[i as usize] > 0 {
            let centroid = if plate_centroids[i as usize].length_squared() > 0.001 {
                 plate_centroids[i as usize].normalize()
            } else {
                 // Should not happen for reasonable plate sizes, but fallback
                 Vec3::Y
            };
            
            // We want the plate to move like it's translating, not spinning.
            // Translation on a sphere is rotation around an axis 90 degrees away.
            // So we want rotation_axis to be perpendicular to the centroid.
            
            // 1. Pick a random movement direction roughly tangent to the surface
            let random_vec = Vec3::new(
                rng.random_range(-1.0..1.0),
                rng.random_range(-1.0..1.0),
                rng.random_range(-1.0..1.0),
            ).normalize_or_zero();
            
            // 2. Project it to be truly tangent at centroid
            let move_dir = (random_vec - random_vec.dot(centroid) * centroid).normalize_or_zero();
            
            // 3. The axis of rotation that produces this movement is perpendicular to both
            // velocity = axis x position  =>  move_dir = axis x centroid
            // implies: axis = centroid x move_dir
            let axis = centroid.cross(move_dir).normalize_or_zero();
            
            settings.plates[i as usize].rotation_axis = axis;
        }
    }
}

fn calculate_geopoint_velocities(settings: &mut PlanetSettings, rng: &mut ChaCha8Rng) {
    for i in 0..settings.geopoints.len() {
        let parent_plate = &settings.plates[settings.geopoints[i].plate_id as usize];
        let position = settings.geopoints[i].position;
        
        // Rigid body rotation: velocity = rotation_axis × position
        // This makes all points rotate around the same axis through the center
        // Result is automatically tangent to the sphere
        let mut velocity = parent_plate.rotation_axis.cross(position);

        // Apply variance rotation around the normal (position)
        let intensity = parent_plate.variance_intensity;
        let dir_var = settings.max_dir_variance * intensity;
        let vel_var = settings.max_vel_variance * intensity;

        let angle =
            rng.random_range(-dir_var..=dir_var) * std::f32::consts::PI;
        let rotation = Quat::from_axis_angle(position, angle);
        velocity = rotation * velocity;

        let speed_mult = 1.0 + rng.random_range(-vel_var..=vel_var);
        settings.geopoints[i].velocity = velocity.normalize_or_zero() * parent_plate.speed * speed_mult;
    }
}

fn generate_continents(
    settings: &mut PlanetSettings,
    adjacency: &[Vec<usize>],
    rng: &mut ChaCha8Rng,
) {
    let n = settings.geopoints.len();
    
    // Reset continent assignments
    settings.continents.clear();
    for i in 0..n {
        settings.geopoints[i].continent_id = None;
    }

    for i in 0..settings.num_continents {
        settings.continents.push(Continent {
            id: i,
            color: [rng.random(), rng.random(), rng.random()],
        });
    }

    let mut continent_frontiers: Vec<Vec<usize>> = vec![Vec::new(); settings.num_continents as usize];
    let mut continent_budgets: Vec<u32> = Vec::new();

    let mut available_indices: Vec<usize> = (0..n).collect();
    for continent_id in 0..settings.num_continents {
        if available_indices.is_empty() {
            break;
        }
        let min_s = settings.continent_size_min.min(settings.continent_size_max);
        let max_s = settings.continent_size_min.max(settings.continent_size_max);
        let budget = rng.random_range(min_s..=max_s);
        continent_budgets.push(budget);

        let pick_idx = rng.random_range(0..available_indices.len());
        let geopoint_idx = available_indices.remove(pick_idx);

        settings.geopoints[geopoint_idx].continent_id = Some(continent_id);
        if continent_budgets[continent_id as usize] > 0 {
            continent_budgets[continent_id as usize] -= 1;
        }

        for &neighbor in &adjacency[geopoint_idx] {
            if settings.geopoints[neighbor].continent_id.is_none() {
                continent_frontiers[continent_id as usize].push(neighbor);
            }
        }
    }

    // Grow continents
    loop {
        let active_indices: Vec<usize> = (0..settings.num_continents as usize)
            .filter(|&cid| !continent_frontiers[cid].is_empty() && continent_budgets[cid] > 0)
            .collect();

        if active_indices.is_empty() {
            break;
        }

        let continent_idx = active_indices[rng.random_range(0..active_indices.len())];
        let frontier_idx = rng.random_range(0..continent_frontiers[continent_idx].len());
        let node_idx = continent_frontiers[continent_idx][frontier_idx];

        let mut valid = true;
        if settings.geopoints[node_idx].continent_id.is_some() {
            valid = false;
        } else if settings.continents_respect_plates {
            let mut allo_plate = None;
            for gp in &settings.geopoints {
                if gp.continent_id == Some(continent_idx as u32) {
                    allo_plate = Some(gp.plate_id);
                    break;
                }
            }
            if let Some(pid) = allo_plate {
                if settings.geopoints[node_idx].plate_id != pid {
                    valid = false;
                }
            }
        }

        if valid {
            settings.geopoints[node_idx].continent_id = Some(continent_idx as u32);
            continent_budgets[continent_idx] -= 1;
            for &neighbor in &adjacency[node_idx] {
                if settings.geopoints[neighbor].continent_id.is_none() {
                    continent_frontiers[continent_idx].push(neighbor);
                }
            }
        }
        continent_frontiers[continent_idx].swap_remove(frontier_idx);
    }
}

fn generate_finepoints(settings: &mut PlanetSettings, rng: &mut ChaCha8Rng) {
    settings.finepoints.clear();
    let total_finepoints = settings.num_finepoints as usize;

    // Pre-generate all random data sequentially (RNG is not thread-safe)
    let random_data: Vec<(Vec3, [u8; 3], f32, f32)> = (0..total_finepoints)
        .map(|_| {
            let pos = Vec3::new(
                rng.random_range(-1.0..1.0),
                rng.random_range(-1.0..1.0),
                rng.random_range(-1.0..1.0),
            )
            .normalize();
            let color = [rng.random(), rng.random(), rng.random()];
            let angle_rand: f32 = rng.random_range(-1.0..=1.0);
            let speed_rand: f32 = rng.random_range(-1.0..=1.0);
            (pos, color, angle_rand, speed_rand)
        })
        .collect();

    // Pre-extract geopoint positions for parallel access
    let gp_data: Vec<(Vec3, u32, u32)> = settings.geopoints.iter()
        .map(|gp| (gp.position, gp.id, gp.plate_id))
        .collect();
    
    // Pre-extract plate data for parallel access
    let plate_data: Vec<(Vec3, f32, f32)> = settings.plates.iter()
        .map(|p| (p.rotation_axis, p.speed, p.variance_intensity))
        .collect();
    
    let max_dir_variance = settings.max_dir_variance;
    let max_vel_variance = settings.max_vel_variance;

    // Parallel finepoint generation
    let finepoints: Vec<Finepoint> = random_data
        .into_par_iter()
        .map(|(pos, color, angle_rand, speed_rand)| {
            // Find nearest Geopoint
            let mut best_dist = f32::MAX;
            let mut best_id = 0u32;
            let mut best_plate_id = 0u32;
            for &(gp_pos, gp_id, plate_id) in &gp_data {
                let dist = pos.distance_squared(gp_pos);
                if dist < best_dist {
                    best_dist = dist;
                    best_id = gp_id;
                    best_plate_id = plate_id;
                }
            }

            let (rotation_axis, speed, variance_intensity) = plate_data[best_plate_id as usize];
            
            // Rigid body rotation: velocity = rotation_axis × position
            let mut velocity = rotation_axis.cross(pos);

            // Apply variance
            let dir_var = max_dir_variance * variance_intensity;
            let vel_var = max_vel_variance * variance_intensity;

            let angle = angle_rand * dir_var * std::f32::consts::PI;
            let rotation = Quat::from_axis_angle(pos, angle);
            velocity = rotation * velocity;

            let speed_mult = 1.0 + speed_rand * vel_var;
            velocity = velocity * speed_mult;

            Finepoint {
                geopoint_id: best_id,
                position: pos,
                color,
                velocity: velocity.normalize_or_zero() * speed,
                stress: 0.0,
                height: 0.0,
                temp_summer: 0.0,
                temp_winter: 0.0,
                wind_summer: Vec3::ZERO,
                wind_winter: Vec3::ZERO,
                hum_summer: 0.0,
                hum_winter: 0.0,
                rain_summer: 0.0,
                rain_winter: 0.0,
                biome: Biome::Ocean,
            }


        })
        .collect();

    settings.finepoints = finepoints;
}


fn calculate_stress_and_elevation(settings: &mut PlanetSettings) {
    let fp_len = settings.finepoints.len();
    
    // Create a temporary read-only view of finepoints to avoid borrowing issues
    struct FpData {
        pos: Vec3,
        vel: Vec3,
        vel_len_sq: f32,  // Pre-cached for performance
        is_continent: bool,
    }
    
    let fp_data: Vec<FpData> = settings.finepoints.iter().map(|fp| {
        let parent_gp = &settings.geopoints[fp.geopoint_id as usize];
        FpData {
            pos: fp.position,
            vel: fp.velocity,
            vel_len_sq: fp.velocity.length_squared(),
            is_continent: parent_gp.continent_id.is_some(),
        }
    }).collect();


    let c_ll = settings.conv_land_land;
    let c_lo = settings.conv_land_ocean;
    let c_ol = settings.conv_ocean_land;
    let c_oo = settings.conv_ocean_ocean;
    let d_ll = settings.div_land_land;
    let d_mx = settings.div_mixed;
    let d_oo = settings.div_ocean_ocean;

    // Parallel computation of height changes and stresses
    let results: Vec<(f32, f32)> = (0..fp_len).into_par_iter().map(|i| {
        let my = &fp_data[i];
        let mut total_height_change = 0.0;
        let mut max_stress = 0.0;
        let mut count = 0;
        
        for j in 0..fp_len {
            if i == j { continue; }
            
            let other = &fp_data[j];
            let dist_sq = my.pos.distance_squared(other.pos);
            
            if dist_sq < 0.02 {
                let dir = (other.pos - my.pos).normalize_or_zero();
                let rel_v = my.vel - other.vel;
                let intensity = rel_v.dot(dir);
                let weight = (1.0 - dist_sq / 0.02).powf(2.0);
                
                if intensity.abs() > 0.001 {
                    let magnitude = intensity.abs();
                    
                    if intensity > max_stress { max_stress = intensity; }
                    else if intensity < max_stress && max_stress <= 0.0 { max_stress = intensity; }
                    else if intensity.abs() > max_stress.abs() { max_stress = intensity; }

                    if intensity > 0.0 {
                        // === CONVERGENT (Collision) ===
                        if my.is_continent && other.is_continent {
                            total_height_change += magnitude * c_ll * weight;
                        } else if my.is_continent && !other.is_continent {
                            total_height_change += magnitude * c_lo * weight;
                        } else if !my.is_continent && other.is_continent {
                            total_height_change += magnitude * c_ol * weight;
                        } else {
                            if my.vel_len_sq > other.vel_len_sq {
                                total_height_change -= magnitude * c_oo * weight;
                            } else {
                                total_height_change += magnitude * c_oo * weight;
                            }
                        }
                    } else {
                        // === DIVERGENT (Rifting) ===
                        if my.is_continent && other.is_continent {
                            total_height_change += magnitude * d_ll * weight;
                        } else if my.is_continent != other.is_continent {
                            total_height_change += magnitude * d_mx * weight;
                        } else {
                            total_height_change += magnitude * d_oo * weight;
                        }
                    }
                    count += 1;
                }
            }
        }
        
        let height_change = if count > 0 {
            total_height_change / (count as f32).max(1.0)
        } else {
            0.0
        };
        
        (height_change, max_stress.clamp(-1.0, 1.0))
    }).collect();
    
    // Apply changes
    for i in 0..fp_len {
        let (height_change, stress) = results[i];
        settings.finepoints[i].stress = stress;

        let parent_gp = &settings.geopoints[settings.finepoints[i].geopoint_id as usize];
        let is_continent = parent_gp.continent_id.is_some();

        let base_height = if is_continent { settings.base_height_land } else { settings.base_height_ocean };
        let modifier = height_change * 5.0;

        settings.finepoints[i].height = (base_height + modifier).clamp(-1.0, 1.0);
    }
}

fn calculate_climate(settings: &mut PlanetSettings) {
    let axial_tilt_rad = settings.axial_tilt.to_radians();
    let temp_equator = settings.temp_equator;
    let temp_pole = settings.temp_pole;
    let lapse_rate = settings.lapse_rate;

    for fp in &mut settings.finepoints {
        let pos = fp.position;
        // Latitude from -PI/2 to PI/2
        let lat = pos.y.asin();
        
        // Calculate temperatures for summer and winter
        // We assume summer in Northern Hemisphere = sun at +axial_tilt
        // winter in Northern Hemisphere = sun at -axial_tilt
        
        let calculate_temp = |sun_lat_offset: f32| {
            let relative_lat = (lat - sun_lat_offset).clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
            let cos_lat = relative_lat.cos();
            
            // Base temperature from latitude
            let base_temp = temp_pole + (temp_equator - temp_pole) * cos_lat;
            
            // Altitude adjustment: height 0.0 is sea level, 1.0 is max height.
            // Let's assume 1.0 height unit = 5000 meters for lapse rate calculation.
            let altitude_m = fp.height.max(0.0) * 5000.0;
            let temp_adj = -(altitude_m / 1000.0) * lapse_rate;
            
            base_temp + temp_adj
        };

        fp.temp_summer = calculate_temp(axial_tilt_rad);
        fp.temp_winter = calculate_temp(-axial_tilt_rad);
    }
}

fn calculate_wind(settings: &mut PlanetSettings, season: Season) {
    let axial_tilt_rad = settings.axial_tilt.to_radians();
    let coriolis = settings.coriolis_strength;
    let intensity = settings.wind_intensity;
    
    // Seasonal offset: +1 for summer (NH tilted toward sun), -1 for winter
    let seasonal_offset = if season == Season::Summer { 1.0 } else { -1.0 };

    for fp in &mut settings.finepoints {
        let pos = fp.position;
        
        // Latitude in radians (-PI/2 to PI/2)
        let lat = pos.y.asin();
        
        // Effective latitude with seasonal shift
        let effective_lat = (lat - axial_tilt_rad * seasonal_offset * 0.3)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        
        // Meridional (N-S) component: 3-cell pattern
        let mut v = -(3.0 * effective_lat).cos();
        
        // In Southern Hemisphere (relative to thermal equator), flip the pattern
        if effective_lat < 0.0 {
            v = -v;
        }
        
        // Zonal (E-W) component: Coriolis-based
        let u = coriolis * v * effective_lat.sin();
        
        // Build tangent basis vectors
        let up = Vec3::Y;
        let east = up.cross(pos).normalize_or_zero();
        let north = pos.cross(east).normalize_or_zero();
        
        // Handle polar singularity
        let wind = if east.length_squared() < 0.001 {
            Vec3::ZERO
        } else {
            (u * east + v * north) * intensity
        };
        
        match season {
            Season::Summer => fp.wind_summer = wind,
            Season::Winter => fp.wind_winter = wind,
        }
    }
}

struct SpatialIndex {
    grid: std::collections::HashMap<(i32, i32, i32), Vec<usize>>,
    cell_size: f32,
    points_ref: *const Vec<Finepoint>, // Unsafe ref specifically for lookup during mutable borrow
}

impl SpatialIndex {
    fn new(points: &Vec<Finepoint>, cell_size: f32) -> Self {
        let mut grid = std::collections::HashMap::new();
        for (i, p) in points.iter().enumerate() {
            let cell = Self::get_cell(p.position, cell_size);
            grid.entry(cell).or_insert(Vec::new()).push(i);
        }
        SpatialIndex { 
            grid, 
            cell_size,
            points_ref: points as *const _,
        }
    }

    fn get_cell(pos: Vec3, size: f32) -> (i32, i32, i32) {
        (
            (pos.x / size).floor() as i32,
            (pos.y / size).floor() as i32,
            (pos.z / size).floor() as i32,
        )
    }

    // In a real ECS or properly architected system we wouldn't use raw pointers like this,
    // but we need to query the point cloud while mutating it.
    // The "points" are fixed in position during this phase, only data changes.
    fn query_nearest_n(&self, pos: Vec3, n: usize) -> Vec<(usize, f32)> {
        let center_cell = Self::get_cell(pos, self.cell_size);
        let mut candidates = Vec::new();
        
        // Check 3x3x3 neighborhood
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let cell = (center_cell.0 + x, center_cell.1 + y, center_cell.2 + z);
                    if let Some(indices) = self.grid.get(&cell) {
                        for &idx in indices {
                            // SAFETY: The points vector is alive as long as 'self' is alive (bound to scope)
                            // and positions are immutable during this phase.
                            let p_pos = unsafe { (&(*self.points_ref))[idx].position };
                            let dist_sq = p_pos.distance_squared(pos);
                            candidates.push((idx, dist_sq));
                        }
                    }
                }
            }
        }
        
        candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        candidates.into_iter().take(n).collect()
    }
}

fn calculate_biomes(settings: &mut PlanetSettings) {
    // Calibrate rainfall: Assume max reasonable rain in sim units is ~1.0
    // Map to mm: 1.0 sim units = 2000 mm (Rainforest threshold)
    // So multiplier = 2000.0
    let precip_multiplier = 2000.0; 

    for fp in &mut settings.finepoints {
        let lat_deg = fp.position.y.asin().to_degrees();
        fp.biome = crate::utils::determine_biome(
            lat_deg,
            fp.height,
            fp.temp_summer,
            fp.temp_winter,
            fp.rain_summer,
            fp.rain_winter,
            precip_multiplier
        );
    }
}

fn calculate_moisture(settings: &mut PlanetSettings, season: Season) {
    let steps = settings.moisture_steps;
    let transport_speed = settings.wind_transport_speed;
    let evap_rate = settings.evaporation_rate;
    let precip_rate = settings.precipitation_rate;
    let orographic_factor = settings.orographic_factor;
    
    // 1. Initialization
    for fp in &mut settings.finepoints {
        match season {
            Season::Summer => {
                fp.rain_summer = 0.0;
                fp.hum_summer = if fp.height <= 0.0 { 1.0 } else { 0.0 };
            }
            Season::Winter => {
                fp.rain_winter = 0.0;
                fp.hum_winter = if fp.height <= 0.0 { 1.0 } else { 0.0 };
            }
        }
    }

    // Build spatial index for advection lookups
    // Choose cell size roughly based on point density
    let cell_size = 0.05; 
    let spatial_index = SpatialIndex::new(&settings.finepoints, cell_size);

    // 2. Simulation Loop
    for _step in 0..steps {
        // We need a double buffer for humidity to avoid order-dependency artifacts
        let old_humidity: Vec<f32> = settings.finepoints.iter().map(|fp| {
            match season {
                Season::Summer => fp.hum_summer,
                Season::Winter => fp.hum_winter,
            }
        }).collect();
        let old_humidity_ptr = old_humidity.as_ptr();

        // Pass 1: Advection & Physics
        for (i, fp) in settings.finepoints.iter_mut().enumerate() {
            // Advection: Trace BACKWARDS along wind
            let wind = match season {
                Season::Summer => fp.wind_summer,
                Season::Winter => fp.wind_winter,
            };
            let upwind_pos = fp.position - wind * transport_speed;
            
            // Sample humidity from upwind
            let neighbors = spatial_index.query_nearest_n(upwind_pos, 3);
            let mut incoming_humidity = 0.0;
            let mut total_weight = 0.0;
            
            if neighbors.is_empty() {
                // If trace goes off-world (shouldn't happen on sphere) or void, use current
                incoming_humidity = unsafe { *old_humidity_ptr.add(i) };
                total_weight = 1.0;
            } else {
                for (idx, dist_sq) in neighbors {
                    let weight = 1.0 / (dist_sq.sqrt() + 1e-6);
                    let val = unsafe { *old_humidity_ptr.add(idx) };
                    incoming_humidity += val * weight;
                    total_weight += weight;
                }
            }
            
            if total_weight > 0.0 {
                incoming_humidity /= total_weight;
            }

            // Physics
            let is_ocean = fp.height <= 0.0;
            let current_height = fp.height;
            
            // Get upwind height to detect slope
            let mut upwind_height = 0.0;
            if total_weight > 0.0 {
                 for (idx, dist_sq) in spatial_index.query_nearest_n(upwind_pos, 3) {
                     let weight = 1.0 / (dist_sq.sqrt() + 1e-6);
                      // SAFETY: accessing height is immutable
                     let h = unsafe { (&(*spatial_index.points_ref))[idx].height };
                     upwind_height += h * weight;
                 }
                 upwind_height /= total_weight;
            } else {
                upwind_height = current_height;
            }
            
            let height_diff = (current_height - upwind_height).max(0.0);
            
            // Evaporation
            let mut humidity = incoming_humidity;
            
            let temp = match season {
                Season::Summer => fp.temp_summer,
                Season::Winter => fp.temp_winter,
            };

            if is_ocean {
                // Determine temp factor (warmer = more evap)
                let evap = evap_rate * 0.1 * (1.0 + temp / 40.0).max(0.0);
                humidity += evap;
            } else {
                // Land Evaporation (Evapotranspiration)
                // Recycle a fraction of the current accumulated rainfall back into humidity
                // This simulates vegetation holding water and re-releasing it
                // We use the rainfall from the PREVIOUS steps (already in fp.rainfall)
                let prev_rain = match season {
                    Season::Summer => fp.rain_summer,
                    Season::Winter => fp.rain_winter,
                };
                // Warmer = more re-evaporation, but need water to exist
                let evap_potential = evap_rate * 0.05 * (1.0 + temp / 30.0).max(0.0);
                let available_water = prev_rain * 0.1; // Only a fraction is surface water accessible for evap
                let actual_evap = evap_potential.min(available_water);
                
                humidity += actual_evap;
                
                // Note: We don't reduce fp.rainfall here because it represents total precip accumulation, 
                // not standing water level.
            }
            
            humidity = humidity.min(1.0); // Saturation
            
            // Precipitation
            let base_rain = humidity * precip_rate;
            // Removed the * 10.0 multiplier
            let orographic_rain = humidity * height_diff * orographic_factor;
            
            let total_rain = base_rain + orographic_rain;
            
            // Update state
            humidity -= total_rain;
            humidity = humidity.max(0.0);
            
            match season {
                Season::Summer => {
                    fp.hum_summer = humidity;
                    fp.rain_summer += total_rain;
                }
                Season::Winter => {
                    fp.hum_winter = humidity;
                    fp.rain_winter += total_rain;
                }
            }
        }
    }
}
