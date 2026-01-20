// Planet configuration and settings resource

use bevy::prelude::*;
use crate::types::{Tile, Plate, Continent, Geopoint, Finepoint, ViewMode, DisplayMode, InterpolationMode};
/// Bevy resource containing all planet configuration and generated data
#[derive(Resource)]
pub struct PlanetSettings {
    pub inspector: InspectorState,
    // Rendering settings
    pub mesh_res: u32,
    pub tex_res: u32,
    pub view_mode: ViewMode,
    pub display_mode: DisplayMode,
    pub show_grid: bool,
    pub seed: String,

    // Points configuration
    pub num_geopoints: u32,
    pub num_finepoints: u32,

    // Plates configuration
    pub num_plates: u32,
    pub max_vel_variance: f32, // Magnitude variance (0.0 - 1.0)
    pub max_dir_variance: f32, // Direction variance (0.0 - 1.0)

    // Continents configuration
    pub num_continents: u32,
    pub continent_size_min: u32,
    pub continent_size_max: u32,
    pub continents_respect_plates: bool,

    // Generated data
    pub geopoints: Vec<Geopoint>,
    pub finepoints: Vec<Finepoint>,
    pub plates: Vec<Plate>,
    pub continents: Vec<Continent>,
    
    // Fractal Noise
    pub noise_intensity: f32,

    // Interpolation
    pub interpolation_mode: InterpolationMode,
    pub interpolation_intensity: f32,

    // Cache (always stores sphere/cube data)
    pub sphere_cache: Vec<Tile>,

    // Elevation Parameters
    pub conv_land_land: f32,
    pub conv_land_ocean: f32,
    pub conv_ocean_land: f32,
    pub conv_ocean_ocean: f32,
    pub div_land_land: f32,
    pub div_mixed: f32,
    pub div_ocean_ocean: f32,
    pub base_height_land: f32,
    pub base_height_ocean: f32,
    
    // Climate Parameters
    pub climate_mode: crate::types::ClimateMode,
    pub climate_opacity: f32,

    pub temp_equator: f32,
    pub temp_pole: f32,
    pub axial_tilt: f32,
    pub lapse_rate: f32,
    pub season: crate::types::Season,
    pub coriolis_strength: f32,
    pub wind_intensity: f32,
    pub wind_arrow_density: f32,
    
    // Moisture params
    pub evaporation_rate: f32,
    pub precipitation_rate: f32,
    pub orographic_factor: f32,
    pub wind_transport_speed: f32,
    pub moisture_steps: usize,

    // State
    pub needs_update: bool,
    pub cache_valid: bool,
    pub texture_valid: bool,
    pub has_climate_data: bool,
}

#[derive(Default)]
pub struct InspectorState {
    pub hovered_sphere_pos: Option<Vec3>,
    pub window_pos: Vec2,
    pub pinned: bool,
    pub just_pinned: bool,
}

impl Default for PlanetSettings {
    fn default() -> Self {
        let mut s = Self {
            inspector: InspectorState::default(),
            mesh_res: 100, // Higher res for Mercator
            tex_res: 256,
            view_mode: ViewMode::Mercator,
            display_mode: DisplayMode::Elevation,
            show_grid: false,
            seed: "42".to_string(),
            num_geopoints: 100,
            num_finepoints: 5000,
            num_plates: 10,
            max_vel_variance: 0.05,
            max_dir_variance: 0.05,
            num_continents: 5,
            continent_size_min: 1,
            continent_size_max: 15,
            continents_respect_plates: true,
            geopoints: Vec::new(),
            finepoints: Vec::new(),
            plates: Vec::new(),
            continents: Vec::new(),
            
            noise_intensity: 0.05,

            interpolation_mode: InterpolationMode::IDWSquared,
            interpolation_intensity: 1.0,

            sphere_cache: Vec::new(),

            // Elevation Defaults
            conv_land_land: 2.0,
            conv_land_ocean: 1.5,
            conv_ocean_land: -1.2,
            conv_ocean_ocean: 0.8,
            div_land_land: -1.0,
            div_mixed: -0.5,
            div_ocean_ocean: 0.5,
            base_height_land: 0.03,
            base_height_ocean: -0.5,

            // Climate Defaults
            climate_mode: crate::types::ClimateMode::None,
            climate_opacity: 0.5,

            temp_equator: 30.0,
            temp_pole: -35.0,
            axial_tilt: 23.5,
            lapse_rate: 6.5,
            season: crate::types::Season::Summer,
            coriolis_strength: 2.0,
            wind_intensity: 2.0,
            wind_arrow_density: 0.2, // Default ~20% of max arrows
            
            evaporation_rate: 0.8,
            precipitation_rate: 0.01,   // Reduced from 0.05
            orographic_factor: 1.0,     // Reduced from 4.0
            wind_transport_speed: 0.1,  // Increased from 0.02
            moisture_steps: 50,         // Increased from 20

            needs_update: true,
            cache_valid: false,
            texture_valid: false,
            has_climate_data: false,
        };
        s.generate_points();
        s
    }
}

impl PlanetSettings {
    pub fn generate_points(&mut self) {
        crate::generation::generate_points(self);
        self.cache_valid = false;
        self.texture_valid = false;
        self.has_climate_data = false;
    }

    pub fn simulate_climate(&mut self) {
        crate::generation::simulate_climate(self);
        self.cache_valid = false;
        self.texture_valid = false;
        self.needs_update = true;
        self.has_climate_data = true;
    }
}
