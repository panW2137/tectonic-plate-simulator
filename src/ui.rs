// Egui UI system for planet settings

use bevy_egui::{egui, EguiContexts};
use bevy::prelude::*;

use crate::settings::PlanetSettings;
use crate::types::{DisplayMode, ViewMode, InterpolationMode};
use crate::utils::elevation_to_color;

/// System that draws the settings UI panels
pub fn ui_system(mut contexts: EguiContexts, mut settings: ResMut<PlanetSettings>) {
    draw_settings_window(contexts.ctx_mut(), &mut settings);
    draw_display_window(contexts.ctx_mut(), &mut settings);
    draw_tectonic_window(contexts.ctx_mut(), &mut settings);
    draw_climate_display_window(contexts.ctx_mut(), &mut settings);
    draw_climate_params_window(contexts.ctx_mut(), &mut settings);
    
    draw_inspector_window(contexts.ctx_mut(), &mut settings);
    
    // Draw legends based on active mode
    if settings.display_mode == DisplayMode::Biomes {
        draw_biome_legend(contexts.ctx_mut());
    }
}

fn draw_settings_window(ctx: &mut egui::Context, settings: &mut PlanetSettings) {
    egui::Window::new("Settings").show(ctx, |ui| {
        // Seed controls
        ui.horizontal(|ui| {
            ui.label("Seed:");
            ui.text_edit_singleline(&mut settings.seed);
            if ui.button("Generate").clicked() {
                settings.generate_points();
                settings.needs_update = true;
            }
            if ui.button("Random").clicked() {
                use rand::Rng;
                let mut rng = rand::rng();
                settings.seed = rng.random::<u64>().to_string();
                settings.generate_points();
                settings.needs_update = true;
            }
        });

        ui.separator();

        // Points configuration
        ui.label("Points Configuration:");
        if ui
            .add(egui::Slider::new(&mut settings.num_geopoints, 1..=100).text("Geopoints"))
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.num_finepoints, 100..=10000).text("Finepoints (Total)"))
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.num_plates, 1..=100).text("Plates"))
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.max_vel_variance, 0.0..=1.0).text("Max Vel Variance"))
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.max_dir_variance, 0.0..=1.0).text("Max Dir Variance"))
            .changed()
        { // No text inside changed block
            settings.generate_points();
            settings.needs_update = true;
        }


        ui.separator();

        // Continents
        ui.label("Continents:");
        if ui
            .add(egui::Slider::new(&mut settings.num_continents, 1..=20).text("Count"))
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.continent_size_min, 1..=100).text("Min Size"))
            .changed()
        {
            if settings.continent_size_min > settings.continent_size_max {
                settings.continent_size_max = settings.continent_size_min;
            }
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .add(egui::Slider::new(&mut settings.continent_size_max, 1..=100).text("Max Size"))
            .changed()
        {
            if settings.continent_size_max < settings.continent_size_min {
                settings.continent_size_min = settings.continent_size_max;
            }
            settings.generate_points();
            settings.needs_update = true;
        }
        if ui
            .checkbox(&mut settings.continents_respect_plates, "Restrict to Plate")
            .changed()
        {
            settings.generate_points();
            settings.needs_update = true;
        }

        ui.separator();

        // Resolution
        ui.label("Mesh Resolution:");
        if ui
            .add(egui::DragValue::new(&mut settings.mesh_res).range(2..=128))
            .changed()
        {
            settings.needs_update = true;
        }

        ui.label("Texture Resolution:");
        if ui
            .add(egui::DragValue::new(&mut settings.tex_res).range(4..=1024))
            .changed()
        {
            settings.needs_update = true;
            settings.cache_valid = false;
        }

        ui.label("Noise Intensity:");
        if ui
            .add(egui::Slider::new(&mut settings.noise_intensity, 0.0..=0.5))
            .changed()
        {
            settings.needs_update = true;
            settings.cache_valid = false;
        }

        ui.separator();

        ui.label("Interpolation:");
        ui.horizontal(|ui| {
            ui.label("Mode:");
            egui::ComboBox::from_id_source("interp_mode")
                .selected_text(format!("{:?}", settings.interpolation_mode))
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut settings.interpolation_mode, InterpolationMode::None, "None").clicked() { settings.cache_valid = false; settings.needs_update = true; }
                    if ui.selectable_value(&mut settings.interpolation_mode, InterpolationMode::IDWLinear, "IDW Linear").clicked() { settings.cache_valid = false; settings.needs_update = true; }
                    if ui.selectable_value(&mut settings.interpolation_mode, InterpolationMode::IDWSquared, "IDW Squared").clicked() { settings.cache_valid = false; settings.needs_update = true; }
                    if ui.selectable_value(&mut settings.interpolation_mode, InterpolationMode::Mean, "Mean").clicked() { settings.cache_valid = false; settings.needs_update = true; }
                });
        });
        
        if settings.interpolation_mode != InterpolationMode::None {
             ui.label("Intensity:");
             if ui.add(egui::Slider::new(&mut settings.interpolation_intensity, 0.0..=1.0)).changed() {
                 settings.cache_valid = false; settings.needs_update = true;
             }
        }

        ui.separator();

        // View Mode
        ui.label("View Mode:");
        if ui
            .radio_value(&mut settings.view_mode, ViewMode::Sphere, "Sphere")
            .changed()
        {
            settings.needs_update = true;
        }
        if ui
            .radio_value(&mut settings.view_mode, ViewMode::Mercator, "Mercator")
            .changed()
        {
            settings.needs_update = true;
        }
        if ui
            .radio_value(&mut settings.view_mode, ViewMode::Unfolded, "Unfolded Cube")
            .changed()
        {
            settings.needs_update = true;
        }
    });
}

fn draw_display_window(ctx: &mut egui::Context, settings: &mut PlanetSettings) {
    egui::Window::new("Display").show(ctx, |ui| {
        if ui.checkbox(&mut settings.show_grid, "Show Latitude/Longitude Grid").changed() {
            settings.needs_update = true;
            settings.texture_valid = false;
        }
        ui.separator();
        ui.label("Texture Layer:");

        let modes = [
            (DisplayMode::Terrain, "Terrain"),
            (DisplayMode::Geopoints, "Geopoints"),
            (DisplayMode::FinepointsParent, "Finepoints (Region)"),
            (DisplayMode::FinepointsUnique, "Finepoints (Unique)"),
            (DisplayMode::PlatesGeopoints, "Plates"),
            (DisplayMode::ContinentsGeopoints, "Continents"),
            (DisplayMode::PlateVelocities, "Plate Velocities"),
            (DisplayMode::TectonicStress, "Tectonic Stress"),
            (DisplayMode::Elevation, "Elevation"),
            (DisplayMode::PlatesWeirdness, "Weirdness"),
            (DisplayMode::Biomes, "Biomes"),
        ];

        for (mode, label) in modes {
            if ui
                .radio_value(&mut settings.display_mode, mode, label)
                .changed()
            {
                settings.needs_update = true;
                settings.texture_valid = false;
            }
        }

        // Season toggle for Terrain mode
        if settings.display_mode == DisplayMode::Terrain {
            ui.separator();
            ui.label("Season:");
            ui.horizontal(|ui| {
                if ui.radio_value(&mut settings.season, crate::types::Season::Summer, "Summer").changed() {
                    settings.texture_valid = false;
                }
                if ui.radio_value(&mut settings.season, crate::types::Season::Winter, "Winter").changed() {
                    settings.texture_valid = false;
                }
            });
        }
    });
}

fn draw_tectonic_window(ctx: &mut egui::Context, settings: &mut PlanetSettings) {
    egui::Window::new("Tectonic Parameters").show(ctx, |ui| {
        ui.set_width(320.0);
        
        ui.label(egui::RichText::new("Base Heights").strong());
        ui.horizontal(|ui| {
            ui.label("Land:");
            if ui.add(egui::DragValue::new(&mut settings.base_height_land).speed(0.01).range(-1.0..=1.0)).changed() {
                settings.generate_points();
                settings.needs_update = true;
            }
            ui.label("Ocean:");
            if ui.add(egui::DragValue::new(&mut settings.base_height_ocean).speed(0.01).range(-1.0..=1.0)).changed() {
                settings.generate_points();
                settings.needs_update = true;
            }
        });

        ui.separator();

        ui.label(egui::RichText::new("Convergent (Collision) Multipliers").strong());
        ui.small("Positive = Elevation Gain, Negative = Loss");
        
        if ui.add(egui::Slider::new(&mut settings.conv_land_land, -5.0..=5.0).text("Land + Land (Himalayas)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.conv_land_ocean, -5.0..=5.0).text("Land side (Subduction)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.conv_ocean_land, -5.0..=5.0).text("Ocean side (Trench)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.conv_ocean_ocean, -5.0..=5.0).text("Ocean + Ocean")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }

        ui.add_space(5.0);
        ui.label(egui::RichText::new("Divergent (Rifting) Multipliers").strong());
        
        if ui.add(egui::Slider::new(&mut settings.div_land_land, -5.0..=5.0).text("Land + Land (Rift Valley)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.div_ocean_ocean, -5.0..=5.0).text("Ocean + Ocean (Ridge)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.div_mixed, -5.0..=5.0).text("Mixed (Land/Sea)")).changed() {
            settings.generate_points(); settings.needs_update = true;
        }

        ui.separator();
        if ui.button("Reset to Defaults").clicked() {
            settings.conv_land_land = 2.0;
            settings.conv_land_ocean = 1.5;
            settings.conv_ocean_land = -1.2;
            settings.conv_ocean_ocean = 0.8;
            settings.div_land_land = -1.0;
            settings.div_mixed = -0.5;
            settings.div_ocean_ocean = 1.2;
            settings.base_height_land = 0.03;
            settings.base_height_ocean = -0.5;
            settings.generate_points();
            settings.needs_update = true;
        }
    });
}


fn draw_climate_display_window(ctx: &mut egui::Context, settings: &mut PlanetSettings) {
    egui::Window::new("Climate Overlay").show(ctx, |ui| {
        ui.label("Overlay Layer:");
        
        let modes = [
            (crate::types::ClimateMode::None, "None"),
            (crate::types::ClimateMode::Temperature, "Temperature"),
            (crate::types::ClimateMode::Wind, "Wind"),
            (crate::types::ClimateMode::Humidity, "Humidity"),
            (crate::types::ClimateMode::Rainfall, "Rainfall"),
        ];

        for (mode, label) in modes {
            if ui.radio_value(&mut settings.climate_mode, mode, label).changed() {
                settings.needs_update = true;
                settings.texture_valid = false;
            }
        }
        
        if settings.climate_mode != crate::types::ClimateMode::None {
            ui.separator();
            ui.label("Opacity:");
            if ui.add(egui::Slider::new(&mut settings.climate_opacity, 0.0..=1.0)).changed() {
                settings.needs_update = true;
                settings.texture_valid = false;
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Season:");
                if ui.selectable_value(&mut settings.season, crate::types::Season::Summer, "Summer").clicked() {
                    settings.needs_update = true;
                    settings.texture_valid = false;
                }
                if ui.selectable_value(&mut settings.season, crate::types::Season::Winter, "Winter").clicked() {
                    settings.needs_update = true;
                    settings.texture_valid = false;
                }
            });
            
            // Show legends for active overlay
            match settings.climate_mode {
                crate::types::ClimateMode::Wind => draw_wind_legend(ctx),
                crate::types::ClimateMode::Humidity => draw_simple_legend(ctx, "Humidity", "Dry", "Wet", crate::utils::humidity_to_color),
                crate::types::ClimateMode::Rainfall => draw_simple_legend(ctx, "Rainfall", "Dry", "Heavy", crate::utils::rainfall_to_color),
                crate::types::ClimateMode::Temperature => {}, // Temp has self-explanatory colors usually, or add if needed
                _ => {}
            }
        }
    });
}

fn draw_climate_params_window(ctx: &mut egui::Context, settings: &mut PlanetSettings) {
    egui::Window::new("Climate Parameters").show(ctx, |ui| {
        ui.set_width(320.0);
        
        if ui.button("Simulate Climate").clicked() {
            settings.simulate_climate();
            settings.needs_update = true;
            settings.texture_valid = false;
        }

        ui.separator();
        
        // ... rest of parameters
        
        ui.label(egui::RichText::new("Temperature Distribution").strong());
        if ui.add(egui::Slider::new(&mut settings.temp_equator, -50.0..=60.0).text("Equator Temp (°C)")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.temp_pole, -100.0..=30.0).text("Pole Temp (°C)")).changed() {
            settings.needs_update = true;
        }
        
        ui.separator();
        ui.label(egui::RichText::new("Orbital Parameters").strong());
        if ui.add(egui::Slider::new(&mut settings.axial_tilt, 0.0..=90.0).text("Axial Tilt (°) ")).changed() {
            settings.needs_update = true;
        }

        ui.separator();
        ui.label(egui::RichText::new("Atmosphere").strong());
        if ui.add(egui::Slider::new(&mut settings.lapse_rate, 0.0..=20.0).text("Lapse Rate (°C/km)")).changed() {
            settings.needs_update = true;
        }
        
        ui.separator();
        ui.label(egui::RichText::new("Wind").strong());
        if ui.add(egui::Slider::new(&mut settings.coriolis_strength, 0.0..=5.0).text("Coriolis Strength")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.wind_intensity, 0.0..=5.0).text("Wind Intensity")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.wind_arrow_density, 0.0..=1.0).text("Arrow Density")).changed() {
            settings.needs_update = true;
        }

        ui.separator();
        ui.label(egui::RichText::new("Moisture").strong());
        if ui.add(egui::Slider::new(&mut settings.evaporation_rate, 0.0..=2.0).text("Evaporation Rate")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.wind_transport_speed, 0.0..=0.1).text("Wind Transport")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.orographic_factor, 0.0..=10.0).text("Orographic Effect")).changed() {
            settings.needs_update = true;
        }
        if ui.add(egui::Slider::new(&mut settings.precipitation_rate, 0.0..=0.2).text("Base Precip Rate")).changed() {
            settings.needs_update = true;
        }
        ui.horizontal(|ui| {
            ui.label("Simulation Steps:");
            if ui.add(egui::DragValue::new(&mut settings.moisture_steps).range(1..=500)).changed() {
                settings.needs_update = true;
            }
        });


        ui.separator();
        if ui.button("Reset to Earth Defaults").clicked() {
            settings.temp_equator = 30.0;
            settings.temp_pole = -30.0;
            settings.axial_tilt = 23.5;
            settings.lapse_rate = 6.5;
            settings.needs_update = true;
        }
    });
}

fn draw_temperature_legend(ctx: &egui::Context, settings: &PlanetSettings) {
    let mode_name = if settings.season == crate::types::Season::Summer { "Summer" } else { "Winter" };
    egui::Window::new(format!("Temperature Legend ({})", mode_name))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-15.0, -15.0))
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                let bar_width = 280.0;
                let bar_height = 24.0;

                ui.label(egui::RichText::new("Temperature (°C)").strong());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, bar_height), egui::Sense::hover());
                
                for i in 0..bar_width as usize {
                    let t = i as f32 / (bar_width - 1.0);
                    // Map t [0..1] to temp [-40..40] for preview
                    let temp = t * 80.0 - 40.0;
                    let color = crate::utils::temperature_to_color(temp);
                    let x_start = rect.min.x + i as f32;
                    let segment_rect = egui::Rect::from_min_max(
                        egui::pos2(x_start, rect.min.y),
                        egui::pos2(x_start + 1.0, rect.max.y)
                    );
                    ui.painter().rect_filled(segment_rect, 0.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                ui.add_space(2.0);
                let label_y = rect.max.y + 2.0;
                ui.painter().text(egui::pos2(rect.min.x, label_y), egui::Align2::LEFT_TOP, "-40", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.min.x + bar_width * 0.5, label_y), egui::Align2::CENTER_TOP, "0", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, "40", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_space(18.0);
            });
        });
}

fn draw_wind_legend(ctx: &egui::Context) {
    egui::Window::new("Wind Speed Legend")
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-15.0, -15.0))
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                let bar_width = 280.0;
                let bar_height = 24.0;

                ui.label(egui::RichText::new("Wind Speed").strong());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, bar_height), egui::Sense::hover());
                
                for i in 0..bar_width as usize {
                    let t = i as f32 / (bar_width - 1.0);
                    // Map t [0..1] to speed [0..1.5] for preview
                    let speed = t * 1.5;
                    let color = crate::utils::wind_speed_to_color(speed);
                    let x_start = rect.min.x + i as f32;
                    let segment_rect = egui::Rect::from_min_max(
                        egui::pos2(x_start, rect.min.y),
                        egui::pos2(x_start + 1.0, rect.max.y)
                    );
                    ui.painter().rect_filled(segment_rect, 0.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                ui.add_space(2.0);
                let label_y = rect.max.y + 2.0;
                ui.painter().text(egui::pos2(rect.min.x, label_y), egui::Align2::LEFT_TOP, "Calm", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, "Stormy", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_space(18.0);
            });
        });
}

fn draw_elevation_legend(ctx: &egui::Context, _settings: &PlanetSettings) {
    egui::Window::new("Elevation Legend")
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-15.0, -15.0))
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui: &mut egui::Ui| {
            ui.vertical(|ui: &mut egui::Ui| {
                let bar_width = 280.0;
                let bar_height = 24.0;

                // Land Elevation
                ui.label(egui::RichText::new("Land Elevation").strong());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, bar_height), egui::Sense::hover());
                
                // Draw Land Gradient
                for i in 0..bar_width as usize {
                    let t = i as f32 / (bar_width - 1.0);
                    let color = elevation_to_color(t);
                    let x_start = rect.min.x + i as f32;
                    let segment_rect = egui::Rect::from_min_max(
                        egui::pos2(x_start, rect.min.y),
                        egui::pos2(x_start + 1.0, rect.max.y)
                    );
                    ui.painter().rect_filled(segment_rect, 0.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
                // Border
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                // Labels for Land
                ui.add_space(2.0);
                let label_y = rect.max.y + 2.0;
                ui.painter().text(egui::pos2(rect.min.x, label_y), egui::Align2::LEFT_TOP, "0.0", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, "1.0", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_space(18.0); // Space for labels

                ui.add_space(5.0);

                // Ocean Depth
                ui.label(egui::RichText::new("Ocean Depth").strong());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, bar_height), egui::Sense::hover());
                
                // Draw Sea Gradient
                for i in 0..bar_width as usize {
                    let t = i as f32 / (bar_width - 1.0);
                    let color = elevation_to_color(-t);
                    let x_start = rect.min.x + i as f32;
                    let segment_rect = egui::Rect::from_min_max(
                        egui::pos2(x_start, rect.min.y),
                        egui::pos2(x_start + 1.0, rect.max.y)
                    );
                    ui.painter().rect_filled(segment_rect, 0.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
                // Border
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                // Labels for Sea
                ui.add_space(2.0);
                let label_y = rect.max.y + 2.0;
                ui.painter().text(egui::pos2(rect.min.x, label_y), egui::Align2::LEFT_TOP, "0.0", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, "-1.0", egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_space(18.0); // Space for labels
            });
        });
}


fn draw_simple_legend<F>(ctx: &egui::Context, title: &str, min_label: &str, max_label: &str, color_map: F) 
where F: Fn(f32) -> [u8; 3]
{
    egui::Window::new(format!("{} Legend", title))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-15.0, -15.0))
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                let bar_width = 280.0;
                let bar_height = 24.0;

                ui.label(egui::RichText::new(title).strong());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, bar_height), egui::Sense::hover());
                
                for i in 0..bar_width as usize {
                    let t = i as f32 / (bar_width - 1.0);
                    let color = color_map(t);
                    let x_start = rect.min.x + i as f32;
                    let segment_rect = egui::Rect::from_min_max(
                        egui::pos2(x_start, rect.min.y),
                        egui::pos2(x_start + 1.0, rect.max.y)
                    );
                    ui.painter().rect_filled(segment_rect, 0.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                ui.add_space(2.0);
                let label_y = rect.max.y + 2.0;
                ui.painter().text(egui::pos2(rect.min.x, label_y), egui::Align2::LEFT_TOP, min_label, egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, max_label, egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.painter().text(egui::pos2(rect.max.x, label_y), egui::Align2::RIGHT_TOP, max_label, egui::FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_space(18.0);
            });
        });
}

fn draw_biome_legend(ctx: &egui::Context) {
    egui::Window::new("Biome Legend")
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-15.0, -15.0))
        .collapsible(false)
        .resizable(false)
        .default_width(200.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                ui.vertical(|ui| {
                    let biomes = [
                        (crate::types::Biome::IceCap, "Ice Cap"),
                        (crate::types::Biome::Tundra, "Tundra"),
                        (crate::types::Biome::Taiga, "Taiga"),
                        (crate::types::Biome::ForestDeciduous, "Deciduous Forest"),
                        (crate::types::Biome::ForestMixed, "Mixed Forest"),
                        (crate::types::Biome::SteppeCold, "Cold Steppe"),
                        (crate::types::Biome::Steppe, "Steppe"),
                        (crate::types::Biome::DesertCold, "Cold Desert"),
                        (crate::types::Biome::Mediterranean, "Mediterranean"),
                        (crate::types::Biome::DesertHot, "Hot Desert"),
                        (crate::types::Biome::Semidesert, "Semidesert"),
                        (crate::types::Biome::ForestSubtropical, "Subtropical Forest"),
                        (crate::types::Biome::ForestRainforest, "Rainforest"),
                        (crate::types::Biome::ForestMonsoon, "Monsoon Forest"),
                        (crate::types::Biome::ForestDryTropical, "Dry Tropical Forest"),
                        (crate::types::Biome::Savanna, "Savanna"),
                        (crate::types::Biome::DesertTropical, "Tropical Desert"),
                        (crate::types::Biome::Alpine, "Alpine"),
                        (crate::types::Biome::SteppeHighland, "High Steppe"),
                        (crate::types::Biome::Ocean, "Ocean (Water)"),
                    ];

                    for (biome, label) in biomes.iter() {
                        ui.horizontal(|ui| {
                            let color = crate::utils::biome_to_color(*biome);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                            ui.label(*label);
                        });
                    }
                });
            });
        });
}

fn draw_inspector_window(ctx: &egui::Context, settings: &mut PlanetSettings) {
    if let Some(pos) = settings.inspector.hovered_sphere_pos {
        let tile = crate::rendering::sample_sphere_cache(pos, &settings.sphere_cache, settings.tex_res);
        
        let mut open = true;
        let mut window = egui::Window::new("Tile Inspector")
            .open(&mut open)
            .pivot(egui::Align2::LEFT_TOP);
            
        // If not pinned or just clicked, force it to follow/teleport to current window_pos (mouse)
        if !settings.inspector.pinned || settings.inspector.just_pinned {
            window = window.fixed_pos(egui::pos2(settings.inspector.window_pos.x, settings.inspector.window_pos.y));
            settings.inspector.just_pinned = false; // Reset after one frame
        } else {
            // If pinned and not just clicked, allow it to be at its last pos but draggable
            window = window.default_pos(egui::pos2(settings.inspector.window_pos.x, settings.inspector.window_pos.y));
        }

        window.show(ctx, |ui| {
                ui.heading("General Info");
                ui.label(format!("Sphere Pos: {:.2}, {:.2}, {:.2}", pos.x, pos.y, pos.z));
                ui.label(format!("Height: {:.4}", tile.height));

                if let Some(fid) = tile.finepoint_id {
                    if (fid as usize) < settings.finepoints.len() {
                        let fp = &settings.finepoints[fid as usize];
                        ui.separator();
                        ui.heading("Biome Info (from Pixel)");
                        ui.horizontal(|ui| {
                            let precip_multiplier = 2000.0;
                            let lat_deg = pos.y.asin().to_degrees();
                            let dynamic_biome = crate::utils::determine_biome(
                                lat_deg,
                                tile.height,
                                tile.temp_summer,
                                tile.temp_winter,
                                tile.rain_summer,
                                tile.rain_winter,
                                precip_multiplier
                            );

                            let color = crate::utils::biome_to_color(dynamic_biome);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                            ui.label(format!("{:?}", dynamic_biome));
                        });

                        ui.separator();
                        ui.heading("Finepoint Info");
                        ui.label(format!("ID: {}", fid));
                        ui.label(format!("Stress: {:.4}", fp.stress));
                        ui.label(format!("Height: {:.4}", fp.height));
                        ui.label(format!("Temp (Summer): {:.1} °C", fp.temp_summer));
                        ui.label(format!("Temp (Winter): {:.1} °C", fp.temp_winter));
                        ui.label(format!("Humidity (Summer): {:.2}", fp.hum_summer));
                        ui.label(format!("Humidity (Winter): {:.2}", fp.hum_winter));
                        ui.label(format!("Rainfall (Summer): {:.2}", fp.rain_summer));
                        ui.label(format!("Rainfall (Winter): {:.2}", fp.rain_winter));
                        ui.label(format!("Velocity: {:.4}, {:.4}, {:.4}", fp.velocity.x, fp.velocity.y, fp.velocity.z));

                        ui.separator();
                        ui.heading("Nearest Point Biome");
                        ui.horizontal(|ui| {
                            let color = crate::utils::biome_to_color(fp.biome);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                            ui.label(format!("{:?}", fp.biome));
                        });
                    }
                }

                if let Some(gid) = tile.geopoint_id {
                    let gp_idx = gid as usize;
                    if gp_idx < settings.geopoints.len() {
                        let gp = &settings.geopoints[gp_idx];
                        ui.separator();
                        ui.heading("Geopoint Info");
                        ui.label(format!("ID: {}", gid));
                        ui.label(format!("Plate ID: {}", gp.plate_id));
                        if let Some(cid) = gp.continent_id {
                            ui.label(format!("Continent ID: {}", cid));
                        } else {
                            ui.label("Continent: Ocean");
                        }
                        ui.label(format!("Velocity: {:.4}, {:.4}, {:.4}", gp.velocity.x, gp.velocity.y, gp.velocity.z));

                        // Plate info
                        if (gp.plate_id as usize) < settings.plates.len() {
                            let plate = &settings.plates[gp.plate_id as usize];
                            ui.separator();
                            ui.heading("Plate Info");
                            ui.label(format!("Speed: {:.4}", plate.speed));
                            ui.label(format!("Weirdness: {:.4}", plate.variance_intensity));
                            ui.label(format!("Rotation Axis: {:.2}, {:.2}, {:.2}", 
                                plate.rotation_axis.x, plate.rotation_axis.y, plate.rotation_axis.z));
                        }
                    }
                }
            });

        if !open {
            settings.inspector.pinned = false;
            settings.inspector.hovered_sphere_pos = None;
        }
    }
}

