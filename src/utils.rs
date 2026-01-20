// Shared utility functions and constants

use bevy::prelude::Vec3;

/// Cube face definitions: (normal, axis_a, axis_b)
/// Used for cube-sphere mapping and unfolded view
pub const CUBE_FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),      // +Y (top)
    (Vec3::NEG_Y, Vec3::X, Vec3::Z),      // -Y (bottom)
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),      // -X (left)
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),      // +X (right)
    (Vec3::Z, Vec3::X, Vec3::Y),          // +Z (front)
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),  // -Z (back)
];

/// Offset positions for unfolded cube view layout
pub const UNFOLDED_OFFSETS: [Vec3; 6] = [
    Vec3::new(0.0, 2.1, 0.0),   // +Y
    Vec3::new(0.0, -2.1, 0.0),  // -Y
    Vec3::new(-2.1, 0.0, 0.0),  // -X
    Vec3::new(2.1, 0.0, 0.0),   // +X
    Vec3::new(0.0, 0.0, 0.0),   // +Z (center)
    Vec3::new(4.2, 0.0, 0.0),   // -Z
];

/// Linear interpolation between two RGB colors
#[inline]
pub fn lerp_color(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
    ]
}

/// Convert elevation value to color
pub fn elevation_to_color(h: f32) -> [u8; 3] {
    if h.abs() < 0.001 {
        return [255, 255, 255];
    }
    if h > 0.0 {
        let h = h.clamp(0.0, 1.0);
        if h < 0.2 {
            lerp_color([0, 100, 0], [150, 255, 0], h / 0.2)
        } else if h < 0.4 {
            lerp_color([150, 255, 0], [255, 255, 0], (h - 0.2) / 0.2)
        } else if h < 0.6 {
            lerp_color([255, 255, 0], [255, 127, 0], (h - 0.4) / 0.2)
        } else if h < 0.8 {
            lerp_color([255, 127, 0], [255, 0, 0], (h - 0.6) / 0.2)
        } else {
            lerp_color([255, 0, 0], [139, 0, 0], ((h - 0.8) / 0.2).clamp(0.0, 1.0))
        }
    } else {
        let d = (-h).clamp(0.0, 1.0);
        if d < 0.33 {
            lerp_color([173, 216, 230], [0, 150, 255], d / 0.33)
        } else if d < 0.66 {
            lerp_color([0, 150, 255], [0, 0, 255], (d - 0.33) / 0.33)
        } else {
            lerp_color([0, 0, 255], [0, 0, 139], ((d - 0.66) / 0.34).clamp(0.0, 1.0))
        }
    }
}

pub fn temperature_to_color(temp: f32) -> [u8; 3] {
    let t = ((temp + 40.0) / 80.0).clamp(0.0, 1.0);
    if t < 0.25 {
        lerp_color([0, 0, 139], [0, 255, 255], t / 0.25)
    } else if t < 0.5 {
        lerp_color([0, 255, 255], [255, 255, 255], (t - 0.25) / 0.25)
    } else if t < 0.75 {
        lerp_color([255, 255, 255], [255, 255, 0], (t - 0.5) / 0.25)
    } else {
        lerp_color([255, 255, 0], [139, 0, 0], (t - 0.75) / 0.25)
    }
}

pub fn wind_speed_to_color(speed: f32) -> [u8; 3] {
    let t = (speed / 5.0).clamp(0.0, 1.0);
    if t < 0.33 {
        lerp_color([255, 255, 255], [0, 255, 255], t / 0.33)
    } else if t < 0.66 {
        lerp_color([0, 255, 255], [0, 0, 255], (t - 0.33) / 0.33)
    } else {
        lerp_color([0, 0, 255], [128, 0, 128], (t - 0.66) / 0.34)
    }
}

pub fn humidity_to_color(humidity: f32) -> [u8; 3] {
    let t = humidity.clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_color([210, 180, 140], [34, 139, 34], t / 0.5)
    } else {
        lerp_color([34, 139, 34], [0, 100, 0], (t - 0.5) / 0.5)
    }
}

pub fn rainfall_to_color(rainfall: f32) -> [u8; 3] {
    let t = (rainfall * 2.0).clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_color([220, 220, 220], [100, 149, 237], t / 0.5)
    } else {
        lerp_color([100, 149, 237], [0, 0, 139], (t - 0.5) / 0.5)
    }
}

pub fn biome_to_color(biome: crate::types::Biome) -> [u8; 3] {
    use crate::types::Biome::*;
    match biome {
        Ocean => [0, 0, 100],
        IceCap => [240, 240, 255],
        Tundra => [200, 220, 230],
        Taiga => [50, 80, 50],
        ForestDeciduous => [34, 139, 34],
        ForestMixed => [60, 100, 60],
        SteppeCold => [180, 160, 130],
        Steppe => [210, 180, 140],
        DesertCold => [160, 160, 160],
        Mediterranean => [154, 205, 50],
        DesertHot => [237, 201, 175],
        Semidesert => [189, 183, 107],
        ForestSubtropical => [107, 142, 35],
        ForestRainforest => [0, 100, 0],
        ForestMonsoon => [0, 100, 50], // Slightly teal/darker green
        ForestDryTropical => [0, 128, 0],
        Savanna => [255, 215, 0],
        DesertTropical => [210, 105, 30],
        Alpine => [220, 220, 220],
        SteppeHighland => [139, 69, 19],
    }
}

/// Returns the "ideal" vegetation/ground color for a biome (e.g. wet season / summer).
/// Snow and drought browning are applied dynamically in sampling.rs based on local conditions.
pub fn biome_to_base_terrain_color(biome: crate::types::Biome) -> [u8; 3] {
    use crate::types::Biome::*;
    
    match biome {
        // Ocean - Deep blue (handled separately usually but good validation)
        Ocean => [20, 50, 120],
        
        // Ice Cap - Base is white
        IceCap => [250, 252, 255],
        
        // Tundra - Mossy/Lichen brown-green
        Tundra => [140, 130, 100],
        
        // Taiga - Dark coniferous green
        Taiga => [35, 70, 35],
        
        // Deciduous - Bright lush green
        ForestDeciduous => [50, 130, 40],
        
        // Mixed Forest - Moderate green
        ForestMixed => [45, 100, 40],
        
        // Cold Steppe - Pale greenish-tan
        SteppeCold => [160, 150, 110],
        
        // Steppe - Golden/tan grass
        Steppe => [180, 170, 80],
        
        // Cold Desert - Grey/tan
        DesertCold => [170, 160, 140],
        
        // Mediterranean - Olive green
        Mediterranean => [90, 120, 60], // Winter/Wet color is "base" growing season locally
        
        // Hot Desert - Sandy tan
        DesertHot => [220, 190, 140],
        
        // Semidesert - Pale tan with faint green
        Semidesert => [180, 170, 120],
        
        // Subtropical - Lush green
        ForestSubtropical => [40, 110, 40],
        
        // Rainforest - Deep jagged green
        ForestRainforest => [20, 80, 25],
        
        // Monsoon - Deep green (wet season)
        ForestMonsoon => [45, 120, 45],
        
        // Dry Tropical - Light green (wet season)
        ForestDryTropical => [70, 120, 50],
        
        // Savanna - Yellow-green (wet season)
        Savanna => [170, 180, 80],
        
        // Tropical Desert - Reddish tan
        DesertTropical => [210, 160, 100],
        
        // Alpine - Grey rock
        Alpine => [140, 140, 145],
        
        // Highland Steppe - Brown/tan
        SteppeHighland => [140, 110, 80],
    }
}

/// Determine biome using SEASONALITY-DRIVEN logic.
/// This uses temperature amplitude (summer-winter difference) as the primary differentiator
/// between tropical/low-latitude and temperate/high-latitude biomes.
/// Eliminates hard latitude lines by relying on climate stability vs seasonality.
pub fn determine_biome(
    latitude_deg: f32,
    height: f32,
    temp_summer: f32,
    temp_winter: f32,
    rain_summer: f32,
    rain_winter: f32,
    precip_multiplier: f32,
) -> crate::types::Biome {
    use crate::types::Biome;

    if height <= 0.0 {
        return Biome::Ocean;
    }

    // Climate metrics
    let t_avg = (temp_summer + temp_winter) / 2.0;
    let t_cold = temp_winter.min(temp_summer);
    let t_warm = temp_winter.max(temp_summer);
    let amplitude = (temp_summer - temp_winter).abs();
    
    let p_summer = rain_summer * precip_multiplier;
    let p_winter = rain_winter * precip_multiplier;
    let p_total = p_summer + p_winter;
    let p_dry = p_summer.min(p_winter);
    let p_wet = p_summer.max(p_winter);
    
    // Aridity Index
    let pet = (t_avg + 10.0).max(1.0) * 58.0;
    let index = if pet > 0.0 { p_total / pet } else { 1.0 };

    let lat = latitude_deg.abs();

    // === ICE CAP / TUNDRA (Extreme cold) ===
    // Check Ice Cap first to allow glaciated peaks in any latitude if cold enough
    if t_warm < 3.0 {
        return Biome::IceCap;
    }

    // === ALTITUDE ZONES ===
    if height > 0.7 {
        if index < 0.35 { return Biome::SteppeHighland; }
        return Biome::Alpine;
    }
    
    // Tropical Montane: High but not extreme altitude in warm latitudes
    if height > 0.35 && t_warm < 18.0 && lat < 35.0 {
        if index < 0.35 { return Biome::SteppeHighland; }
        return Biome::Alpine;
    }

    // === TUNDRA ===
    if t_warm < 13.0 {
        if amplitude > 10.0 {
            return Biome::Tundra;
        }
        return Biome::Alpine; 
    }

    // === SEASONAL BIOMES (High Amplitude) ===
    // Temperate and Boreal biomes characterized by strong seasonal shifts
    if amplitude > 12.0 {
        // TAIGA / BOREAL (Cold winters)
        if t_cold < -10.0 {
            if index < 0.25 { return Biome::DesertCold; }
            if index < 0.45 { return Biome::SteppeCold; }
            return Biome::Taiga;
        }

        // TEMPERATE ZONE
        // Aridity
        if index < 0.2 { 
            if t_avg < 10.0 { return Biome::DesertCold; }
            return Biome::DesertHot; 
        }
        if index < 0.2 { 
            if t_avg < 10.0 { return Biome::DesertCold; }
            return Biome::DesertHot; 
        }
        // Split Steppe / Semidesert logic
        if index < 0.35 {
            return Biome::Semidesert;
        }
        if index < 0.55 { 
            if t_avg < 12.0 { return Biome::SteppeCold; }
            return Biome::Steppe; 
        }

        // Mediterranean (Dry summer)
        // Hard to define purely without latitude, but we use seasonality ratio
        if p_summer < p_winter * 0.35 && t_avg > 10.0 && t_avg < 22.0 && amplitude > 10.0 {
            return Biome::Mediterranean;
        }

        // Monsoon (Wet Summer, Dry Winter)
        // Catches "Deciduous" look-alikes that are actually subtropical/monsoonal
        if p_summer > p_winter * 2.5 && t_cold > 2.0 && p_total > 800.0 {
            return Biome::ForestMonsoon;
        }

        // Deciduous vs Mixed based on winter severity and amplitude
        if t_cold > -5.0 && amplitude < 25.0 {
            return Biome::ForestDeciduous;
        }
        return Biome::ForestMixed;
    }

    // === STABLE/LOW AMPLITUDE BIOMES (Tropical / Subtropical) ===
    
    // TROPICAL (Consistently warm)
    if t_cold > 15.0 {
        // Arid - Expanded transition
        if index < 0.15 { return Biome::DesertTropical; }
        if index < 0.30 { return Biome::Semidesert; } // Added Semidesert to tropics
        if index < 0.50 { return Biome::Savanna; }    // Raised threshold slightly

        // Wet Tropics
        let seasonality_ratio = if p_wet > 0.001 { p_dry / p_wet } else { 0.0 };
        
        // Dry Forest / Savanna shift based on dry season intensity
        if p_dry < 60.0 {
            if p_total > 1500.0 { return Biome::ForestDryTropical; }
            return Biome::Savanna;
        }

        if p_total > 1200.0 && seasonality_ratio > 0.3 {
            return Biome::ForestRainforest;
        }
        
        return Biome::ForestSubtropical; // Tropical fallback
    }

    // SUBTROPICAL / TRANSITION (Mild winters, low to moderate amplitude)
    if index < 0.15 { return Biome::DesertHot; }
    if index < 0.45 { return Biome::Semidesert; } // Expanded threshold
    
    if p_summer < p_winter * 0.4 && t_avg < 22.0 {
        return Biome::Mediterranean;
    }

    return Biome::ForestSubtropical;
}
