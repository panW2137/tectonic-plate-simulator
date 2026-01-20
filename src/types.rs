// Core data types for world generation

use bevy::prelude::*;

/// How the planet is displayed in 3D space
#[derive(Default, PartialEq, Clone, Copy)]
pub enum ViewMode {
    #[default]
    Sphere,
    Mercator,
    Unfolded,
}

/// What data layer to visualize on the planet texture
#[derive(Default, PartialEq, Clone, Copy)]
pub enum DisplayMode {
    #[default]
    Terrain,
    Geopoints,
    FinepointsParent,
    FinepointsUnique,
    PlatesGeopoints,
    ContinentsGeopoints,
    PlateVelocities,
    TectonicStress,
    Elevation,
    PlatesWeirdness,
    Biomes,
}

#[derive(Default, PartialEq, Clone, Copy)]
pub enum ClimateMode {
    #[default]
    None,
    Temperature,
    Wind,
    Humidity,
    Rainfall,
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Season {
    #[default]
    Summer,
    Winter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InterpolationMode {
    None,
    #[default]
    IDWLinear,
    IDWSquared,
    Mean,
}

/// A tectonic plate with movement properties
pub struct Plate {
    pub id: u32,
    pub color: [u8; 3],
    pub rotation_axis: Vec3,
    pub base_direction: Vec3,
    pub speed: f32,
    pub variance_intensity: f32,
}

/// A continental landmass
pub struct Continent {
    pub id: u32,
    pub color: [u8; 3],
}

/// A coarse-grained point on the planet surface
pub struct Geopoint {
    pub id: u32,
    pub position: Vec3,
    pub color: [u8; 3],
    pub plate_id: u32,
    pub continent_id: Option<u32>,
    pub velocity: Vec3,
}

/// A fine-grained point on the planet surface
pub struct Finepoint {
    pub geopoint_id: u32,
    pub position: Vec3,
    pub color: [u8; 3],
    pub velocity: Vec3,
    pub stress: f32,
    pub height: f32,
    pub temp_summer: f32,
    pub temp_winter: f32,
    pub wind_summer: Vec3,
    pub wind_winter: Vec3,
    pub hum_summer: f32,
    pub hum_winter: f32,
    pub rain_summer: f32,
    pub rain_winter: f32,
    pub biome: Biome,
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Biome {
    #[default]
    Ocean,
    IceCap,
    Tundra,
    Taiga,
    ForestDeciduous,
    ForestMixed,
    SteppeCold,      // NEW: Cold semi-arid (like Mongolia)
    Steppe,
    DesertCold,
    Mediterranean,
    DesertHot,
    Semidesert,
    ForestSubtropical,
    ForestRainforest,
    ForestDryTropical, // Tropical with dry season
    ForestMonsoon, // New biome for subtropical seasonal rainfall
    Savanna,
    DesertTropical,
    Alpine,
    SteppeHighland,
}

/// Cached data for a single pixel on the planet texture
#[derive(Default, Clone, Copy)]
pub struct Tile {
    pub terrain_color: [u8; 3],  // From noise/terrain
    pub geopoint_id: Option<u32>, // Nearest geopoint
    pub finepoint_id: Option<u32>, // Nearest finepoint
    pub height: f32, // Interpolated height
    pub temp_summer: f32,
    pub temp_winter: f32,
    pub wind_summer: Vec3,
    pub wind_winter: Vec3,
    pub hum_summer: f32,
    pub hum_winter: f32,
    pub rain_summer: f32,
    pub rain_winter: f32,
}
