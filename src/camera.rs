// Camera controller and scene setup

use bevy::{input::mouse::{MouseMotion, MouseWheel}, prelude::*, window::PrimaryWindow};
use bevy_egui::EguiContexts;

use crate::settings::PlanetSettings;
use crate::types::ViewMode;
use crate::utils::{CUBE_FACES, UNFOLDED_OFFSETS};

/// Component for camera orbit control
#[derive(Component)]
pub struct CameraController {
    pub distance: f32,
    pub phi: f32,
    pub theta: f32,
    pub target: Vec3,
}

/// Setup the initial scene with lights and camera
pub fn setup(mut commands: Commands) {
    // Main light
    commands.spawn((
        PointLight {
            shadows_enabled: true,
            intensity: 2_000_000.0,
            range: 20.0,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));
    
    // Fill light
    commands.spawn((
        PointLight {
            shadows_enabled: false,
            intensity: 1_000_000.0,
            ..default()
        },
        Transform::from_xyz(-4.0, -8.0, -4.0),
    ));

    // Camera
    commands.spawn((
        Camera3d::default(),
        CameraController {
            distance: 5.0,
            phi: 1.5,
            theta: 0.5,
            target: Vec3::ZERO,
        },
        Transform::from_xyz(-2.0, 2.5, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// System that handles camera input and updates the camera transform
pub fn camera_controller_system(
    mouse_button: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut mouse_wheel: EventReader<MouseWheel>,
    settings: Res<PlanetSettings>,
    mut query: Query<(&mut CameraController, &mut Transform)>,
) {
    let (mut controller, mut transform) = query.single_mut();

    // Zoom
    for event in mouse_wheel.read() {
        let zoom_sensitivity = 0.5;
        controller.distance -= event.y * zoom_sensitivity;
        controller.distance = controller.distance.max(0.1).min(30.0);
    }

    // Rotation / Pan
    if mouse_button.pressed(MouseButton::Right) {
        for event in mouse_motion.read() {
            let sensitivity = 0.005;
            match settings.view_mode {
                ViewMode::Sphere => {
                    controller.theta -= event.delta.x * sensitivity;
                    controller.phi -= event.delta.y * sensitivity;
                    controller.phi = controller.phi.clamp(0.1, std::f32::consts::PI - 0.1);
                }
                _ => {
                    let pan_sensitivity = 0.002 * controller.distance;
                    controller.target.x -= event.delta.x * pan_sensitivity;
                    controller.target.y += event.delta.y * pan_sensitivity;
                }
            }
        }
    } else {
        mouse_motion.clear();
    }

    // Update transform
    match settings.view_mode {
        ViewMode::Sphere => {
            let x = controller.distance * controller.phi.sin() * controller.theta.sin();
            let y = controller.distance * controller.phi.cos();
            let z = controller.distance * controller.phi.sin() * controller.theta.cos();
            transform.translation = Vec3::new(x, y, z);
            transform.look_at(Vec3::ZERO, Vec3::Y);
        }
        _ => {
            let actual_target = if settings.view_mode == ViewMode::Unfolded {
                controller.target + Vec3::new(1.05, 0.0, 0.0)
            } else {
                controller.target
            };
            transform.translation = actual_target + Vec3::new(0.0, 0.0, controller.distance);
            transform.look_at(actual_target, Vec3::Y);
        }
    }
}

pub fn inspector_picking_system(
    mut contexts: EguiContexts,
    window_query: Query<&Window, With<PrimaryWindow>>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<PlanetSettings>,
) {
    let window = window_query.single();
    let (camera, camera_transform) = camera_query.single();

    if contexts.ctx_mut().is_pointer_over_area() || contexts.ctx_mut().wants_pointer_input() {
        return;
    }

    if let Some(cursor_pos) = window.cursor_position() {
        // Calculate hit
        if let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) {
            let hit_pos = match settings.view_mode {
                ViewMode::Sphere => {
                    // Ray-Sphere intersection (origin, radius 1)
                    let p = ray.origin;
                    let d = ray.direction;
                    let b = p.dot(*d);
                    let c = p.length_squared() - 1.0;
                    let h = b * b - c;
                    if h < 0.0 {
                        None
                    } else {
                        let t = -b - h.sqrt();
                        if t > 0.0 {
                            Some(p + t * *d)
                        } else {
                            None
                        }
                    }
                }
                ViewMode::Mercator => {
                    // Ray-Plane Z=0 intersection
                    let p = ray.origin;
                    let d = ray.direction;
                    if d.z.abs() < 1e-6 {
                        None
                    } else {
                        let t = -p.z / d.z;
                        if t > 0.0 {
                            let hit = p + t * *d;
                            if hit.x.abs() <= 3.14159 && hit.y.abs() <= 1.57079 {
                                let u = (hit.x / 6.28318) + 0.5;
                                let v = 0.5 - (hit.y / 3.14159);
                                let lon = (u - 0.5) * 2.0 * std::f32::consts::PI;
                                let lat = (0.5 - v) * std::f32::consts::PI;
                                let sx = lat.cos() * lon.cos();
                                let sy = lat.sin();
                                let sz = lat.cos() * lon.sin();
                                Some(Vec3::new(sx, sy, sz))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                }
                ViewMode::Unfolded => {
                    // Ray-Plane Z=0 intersection
                    let p = ray.origin;
                    let d = ray.direction;
                    if d.z.abs() < 1e-6 {
                        None
                    } else {
                        let t = -p.z / d.z;
                        if t > 0.0 {
                            let hit = p + t * *d;
                            
                            let unfolded_offsets = UNFOLDED_OFFSETS;
                            let faces = CUBE_FACES;

                            let mut result = None;
                            for (i, offset) in unfolded_offsets.iter().enumerate() {
                                if (hit.x - offset.x).abs() <= 1.0 && (hit.y - offset.y).abs() <= 1.0 {
                                    let ux = (hit.x - offset.x + 1.0) / 2.0;
                                    let uy = (hit.y - offset.y + 1.0) / 2.0;
                                    let (normal, axis_a, axis_b) = faces[i];
                                    result = Some((normal + (ux - 0.5) * 2.0 * axis_a + (uy - 0.5) * 2.0 * axis_b).normalize());
                                    break;
                                }
                            }
                            result
                        } else {
                            None
                        }
                    }
                }
            };

            if mouse_button.just_pressed(MouseButton::Left) {
                if let Some(pos) = hit_pos {
                    settings.inspector.hovered_sphere_pos = Some(pos);
                    settings.inspector.pinned = true;
                    settings.inspector.just_pinned = true;
                    settings.inspector.window_pos = cursor_pos;
                } else {
                    settings.inspector.pinned = false;
                    settings.inspector.hovered_sphere_pos = None;
                }
            }
        }
    }
}
