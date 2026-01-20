// Texture sampling functions for planet visualization

use bevy::prelude::*;
use crate::settings::PlanetSettings;
use crate::types::{DisplayMode, Tile, Season};
use crate::utils::elevation_to_color;

/// Sample the color for a point on the sphere based on the current display mode
pub fn sample_color(tile: &Tile, _sphere_p: Vec3, settings: &PlanetSettings) -> [u8; 3] {
    // 1. Sample Base Color
    let base_color = match settings.display_mode {
        DisplayMode::Terrain => sample_terrain(tile, _sphere_p, settings),
        DisplayMode::Geopoints => sample_geopoints(tile, settings),
        DisplayMode::FinepointsParent => sample_finepoints_parent(tile, settings),
        DisplayMode::FinepointsUnique => sample_finepoints_unique(tile, settings),
        DisplayMode::PlatesGeopoints => sample_plates_geopoints(tile, settings),
        DisplayMode::ContinentsGeopoints => sample_continents_geopoints(tile, settings),
        DisplayMode::PlateVelocities => sample_plate_velocities(tile, settings),
        DisplayMode::TectonicStress => sample_tectonic_stress(tile, settings),
        DisplayMode::Elevation => elevation_to_color(tile.height),
        DisplayMode::PlatesWeirdness => sample_plates_weirdness(tile, settings),
        DisplayMode::Biomes => sample_biomes(tile, _sphere_p, settings),
    };

    // 2. Prepare Base Color as Float
    let mut final_color_f32 = Vec3::new(base_color[0] as f32, base_color[1] as f32, base_color[2] as f32);

    // 3. Sample Overlay Color (if any) and Blend
    if settings.climate_mode != crate::types::ClimateMode::None && settings.has_climate_data {
        let overlay_color = match settings.climate_mode {
            crate::types::ClimateMode::Temperature => {
                let temp = if settings.season == Season::Summer { tile.temp_summer } else { tile.temp_winter };
                crate::utils::temperature_to_color(temp)
            }
            crate::types::ClimateMode::Wind => {
                let wind = if settings.season == Season::Summer { tile.wind_summer } else { tile.wind_winter };
                crate::utils::wind_speed_to_color(wind.length())
            }
            crate::types::ClimateMode::Humidity => {
                let hum = if settings.season == Season::Summer { tile.hum_summer } else { tile.hum_winter };
                crate::utils::humidity_to_color(hum)
            }
            crate::types::ClimateMode::Rainfall => {
                let rain = if settings.season == Season::Summer { tile.rain_summer } else { tile.rain_winter };
                crate::utils::rainfall_to_color(rain)
            }
            crate::types::ClimateMode::None => [0, 0, 0], // unreachable
        };

        let alpha = settings.climate_opacity.clamp(0.0, 1.0);
        let overlay_vec = Vec3::new(overlay_color[0] as f32, overlay_color[1] as f32, overlay_color[2] as f32);
        
        // Linear interpolation
        final_color_f32 = final_color_f32 * (1.0 - alpha) + overlay_vec * alpha;
    }


    // 4. Grid Overlay (Optional)
    if settings.show_grid {
        let grid_alpha = sample_grid(_sphere_p, settings);
        if grid_alpha > 0.0 {
            // Blend Grid (Black)
            final_color_f32 = final_color_f32 * (1.0 - grid_alpha); // Grid is black, so just darken
        }
    }

    [final_color_f32.x as u8, final_color_f32.y as u8, final_color_f32.z as u8]
}

fn sample_grid(pos: Vec3, settings: &PlanetSettings) -> f32 {
    let lat = pos.y.asin();
    let lon = pos.z.atan2(pos.x);

    let lat_deg = lat.to_degrees();
    let lon_deg = lon.to_degrees();

    let grid_step = 30.0;
    
    // Line widths (in degrees)
    // We increase these to ensure visibility at lower resolutions (where 1 deg < 1 pixel)
    let grid_width = 1.0;
    let thick_width = 2.5;

    let dist_lat_grid = (lat_deg % grid_step).abs();
    let dist_lat_grid = dist_lat_grid.min(grid_step - dist_lat_grid);
    
    let dist_lon_grid = (lon_deg % grid_step).abs();
    let dist_lon_grid = dist_lon_grid.min(grid_step - dist_lon_grid);

    // Tropics & Equator
    let tilt = settings.axial_tilt;
    let dist_tropic_n = (lat_deg - tilt).abs();
    let dist_tropic_s = (lat_deg + tilt).abs();
    let dist_equator = lat_deg.abs();

    // Check thick lines first (Equator, Tropics)
    if dist_equator < thick_width / 2.0 || dist_tropic_n < thick_width / 2.0 || dist_tropic_s < thick_width / 2.0 {
        return 0.9; // Very visible for main lines
    }

    // Check grid lines
    if dist_lat_grid < grid_width / 2.0 || dist_lon_grid < grid_width / 2.0 {
        return 0.5; // Moderate alpha for standard grid
    }

    0.0
}



fn sample_plates_weirdness(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(gid) = tile.geopoint_id {
        let plate_id = settings.geopoints[gid as usize].plate_id;
        let intensity = settings.plates[plate_id as usize].variance_intensity;
        [(intensity * 255.0) as u8, (intensity * 255.0) as u8, 0]
    } else {
        [0, 0, 0]
    }
}

fn sample_geopoints(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(id) = tile.geopoint_id {
        settings.geopoints[id as usize].color
    } else {
        [0, 0, 0]
    }
}

fn sample_finepoints_parent(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(fid) = tile.finepoint_id {
        let parent_id = settings.finepoints[fid as usize].geopoint_id;
        settings.geopoints[parent_id as usize].color
    } else {
        [0, 0, 0]
    }
}

fn sample_finepoints_unique(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(fid) = tile.finepoint_id {
        settings.finepoints[fid as usize].color
    } else {
        [0, 0, 0]
    }
}

fn sample_plates_geopoints(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(gid) = tile.geopoint_id {
        let plate_id = settings.geopoints[gid as usize].plate_id;
        settings.plates[plate_id as usize].color
    } else {
        [0, 0, 0]
    }
}

fn sample_continents_geopoints(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(gid) = tile.geopoint_id {
        match settings.geopoints[gid as usize].continent_id {
            Some(cid) => settings.continents[cid as usize].color,
            None => [0, 0, 139], // Ocean
        }
    } else {
        [0, 0, 0]
    }
}

fn sample_plate_velocities(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(fid) = tile.finepoint_id {
        let fp = &settings.finepoints[fid as usize];
        let speed = fp.velocity.length();
        if speed < 0.5 {
            let t = speed * 2.0;
            [(t * 255.0) as u8, 255, 0]
        } else {
            let t = (speed - 0.5) * 2.0;
            [255, ((1.0 - t) * 255.0) as u8, 0]
        }
    } else {
        [0, 0, 0]
    }
}

fn sample_tectonic_stress(tile: &Tile, settings: &PlanetSettings) -> [u8; 3] {
    if let Some(fid) = tile.finepoint_id {
        let s = settings.finepoints[fid as usize].stress;
        if s < 0.0 {
            let t = (-s).clamp(0.0, 1.0);
            [0, 0, (t * 255.0) as u8]
        } else {
            let t = s.clamp(0.0, 1.0);
            [(t * 255.0) as u8, 0, 0]
        }
    } else {
        [0, 0, 0]
    }
}

fn sample_biomes(tile: &Tile, sphere_p: Vec3, _settings: &PlanetSettings) -> [u8; 3] {
    if tile.height <= 0.0 {
        return crate::utils::biome_to_color(crate::types::Biome::Ocean);
    }
    
    // Calculate biome on the fly for the interpolated data
    // This prevents "ocean biome" leakage onto land pixels or vice versa
    let precip_multiplier = 2000.0; // Must match generation.rs
    
    let lat_deg = sphere_p.y.asin().to_degrees();

    let biome = crate::utils::determine_biome(
        lat_deg,
        tile.height,
        tile.temp_summer,
        tile.temp_winter,
        tile.rain_summer,
        tile.rain_winter,
        precip_multiplier
    );

    crate::utils::biome_to_color(biome)
}

/// Sample terrain color for realistic satellite view.
/// Uses biome + interpolated variables to determine dynamic seasonal color.
fn sample_terrain(tile: &Tile, sphere_p: Vec3, settings: &PlanetSettings) -> [u8; 3] {
    // Ocean handling
    if tile.height <= 0.0 {
        let depth = (-tile.height).clamp(0.0, 1.0);
        // Deeper = darker blue (lerp from shallow to deep)
        let c_shallow = Vec3::new(30.0, 70.0, 150.0);
        let c_deep    = Vec3::new(10.0, 25.0, 80.0);
        let col = c_shallow.lerp(c_deep, depth);
        return [col.x as u8, col.y as u8, col.z as u8];
    }
    
    // Calculate biome
    let precip_multiplier = 2000.0;
    let lat_deg = sphere_p.y.asin().to_degrees();

    let biome = crate::utils::determine_biome(
        lat_deg,
        tile.height,
        tile.temp_summer,
        tile.temp_winter,
        tile.rain_summer,
        tile.rain_winter,
        precip_multiplier
    );

    // Determines local conditions based on global season selection
    // settings.season == Summer means Northern Hemisphere Summer (July) logic
    // tile.temp_summer stores temperature during NH Summer / SH Winter
    let (local_temp, local_rain) = if settings.season == crate::types::Season::Summer {
        (tile.temp_summer, tile.rain_summer * precip_multiplier)
    } else {
        (tile.temp_winter, tile.rain_winter * precip_multiplier)
    };

    // Get ideal base color
    let base_rgb = crate::utils::biome_to_base_terrain_color(biome);
    let mut color = Vec3::new(base_rgb[0] as f32, base_rgb[1] as f32, base_rgb[2] as f32);

    // === DYNAMIC LAYERS ===

    // 1. Drying / Browning (Dormancy)
    // Applies when dry or cold-but-not-snowy (dormant deciduous)
    // - Deciduous/Mixed forests go brown if cold (but > snow temp) OR if dry
    // - Savanna/Steppe go brown if dry
    let mut dry_factor = 0.0;
    
    match biome {
        // Forests that lose leaves or brown due to drought/cold
        crate::types::Biome::ForestDeciduous 
        | crate::types::Biome::ForestMonsoon 
        | crate::types::Biome::ForestDryTropical 
        | crate::types::Biome::Savanna 
        | crate::types::Biome::Steppe 
        | crate::types::Biome::SteppeCold 
        | crate::types::Biome::Semidesert 
        | crate::types::Biome::ForestMixed => {
            // Dryness threshold (approx < 40mm/month is dry)
            let moisture_factor = (1.0 - (local_rain / 50.0)).clamp(0.0, 1.0);
            
            // Cold dominance (for deciduous winter dormancy before snow)
            let cold_dormancy = (1.0 - (local_temp - 5.0) / 10.0).clamp(0.0, 1.0);
            
            dry_factor = moisture_factor.max(cold_dormancy);
        },
        _ => {
            // Other biomes (Evergreen, Desert) don't brown significantly
            dry_factor = 0.0;
        }
    }

    // Apply Browning
    let dry_color = Vec3::new(140.0, 120.0, 80.0); // Generic dry vegetation brown
    color = color.lerp(dry_color, dry_factor * 0.8);

    // 2. Snow Cover
    // Smooth transition from 2.0C down to -5.0C
    let snow_factor = (1.0 - (local_temp - -5.0) / 7.0).clamp(0.0, 1.0);
    
    // Deserts don't hold snow as well, reducing factor? No, snow is snow.
    if snow_factor > 0.0 {
        let snow_color = Vec3::new(245.0, 250.0, 255.0);
        color = color.lerp(snow_color, snow_factor * 0.95);
    }

    // 3. Elevation Shading (Simple lighting)
    let elev_shade = (tile.height * 0.2).clamp(0.0, 0.2);
    color = color * (1.0 + elev_shade);

    [color.x.min(255.0) as u8, color.y.min(255.0) as u8, color.z.min(255.0) as u8]
}
