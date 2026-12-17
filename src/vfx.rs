#[cfg(not(target_os = "android"))]
mod desktop_hanabi {
    use crate::player::PlayerRoot;
    use crate::{ActiveWorld, DayNightCycle, GamePhase, GraphicsQuality, GraphicsSettings};
    use bevy::prelude::*;
    use bevy_hanabi::prelude::{
        AccelModifier, Attribute, ColorOverLifetimeModifier, EffectAsset, ExprWriter, HanabiPlugin,
        LinearDragModifier, OrientMode, OrientModifier, ParticleEffect, SetAttributeModifier,
        SetPositionSphereModifier, SetVelocitySphereModifier, ShapeDimension, SpawnerSettings,
    };

    pub struct VfxPlugin;

    impl Plugin for VfxPlugin {
        fn build(&self, app: &mut App) {
            app.add_plugins(HanabiPlugin)
                .add_systems(Startup, setup_atmospheric_vfx)
                .add_systems(Update, update_atmospheric_vfx);
        }
    }

    #[derive(Component)]
    struct VfxRainEmitter;

    #[derive(Component)]
    struct VfxFireflyEmitter;

    #[derive(Component)]
    struct VfxCaveSporesEmitter;

    #[derive(Component)]
    struct VfxEmberEmitter;

    fn setup_atmospheric_vfx(
        mut commands: Commands,
        mut effects: ResMut<Assets<EffectAsset>>,
    ) {
        let (rain_cap, rain_rate, ff_cap, ff_rate, spore_cap, spore_rate, ember_cap, ember_rate) =
            (2048_u32, 460.0_f32, 256_u32, 26.0_f32, 384_u32, 42.0_f32, 256_u32, 22.0_f32);

        // 1. Tropical Forest Rain (GPU compute)
        let rain_handle = {
            let writer = ExprWriter::new();
            let init_pos = SetPositionSphereModifier {
                center: writer.lit(Vec3::new(0.0, 9.5, 0.0)).expr(),
                radius: writer.lit(16.0_f32).expr(),
                dimension: ShapeDimension::Volume,
            };
            let init_vel = SetAttributeModifier::new(
                Attribute::VELOCITY,
                writer.lit(Vec3::new(0.6, -12.5, -0.35)).expr(),
            );
            let init_lifetime = SetAttributeModifier::new(
                Attribute::LIFETIME,
                writer.lit(0.75_f32).uniform(writer.lit(1.25_f32)).expr(),
            );
            let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0_f32).expr());
            let init_size = SetAttributeModifier::new(Attribute::SIZE, writer.lit(0.032_f32).expr());
            let gravity = AccelModifier::new(writer.lit(Vec3::new(0.25, -4.5, -0.15)).expr());

            let mut grad: bevy_hanabi::Gradient<Vec4> = bevy_hanabi::Gradient::new();
            grad.add_key(0.0, Vec4::new(0.58, 0.68, 0.80, 0.0));
            grad.add_key(0.12, Vec4::new(0.62, 0.72, 0.84, 0.34));
            grad.add_key(0.85, Vec4::new(0.55, 0.65, 0.78, 0.28));
            grad.add_key(1.0, Vec4::new(0.50, 0.60, 0.72, 0.0));

            let module = writer.finish();
            effects.add(
                EffectAsset::new(rain_cap, SpawnerSettings::rate(rain_rate.into()), module)
                    .with_name("wono_rain")
                    .init(init_pos)
                    .init(init_vel)
                    .init(init_lifetime)
                    .init(init_age)
                    .init(init_size)
                    .update(gravity)
                    .render(ColorOverLifetimeModifier::new(grad))
                    .render(OrientModifier {
                        mode: OrientMode::ParallelCameraDepthPlane,
                        rotation: None,
                    }),
            )
        };

        // 2. Mystical Forest Fireflies (kunang-kunang malam, HDR glow)
        let firefly_handle = {
            let writer = ExprWriter::new();
            let init_pos = SetPositionSphereModifier {
                center: writer.lit(Vec3::new(0.0, 1.8, 0.0)).expr(),
                radius: writer.lit(14.0_f32).expr(),
                dimension: ShapeDimension::Volume,
            };
            let init_vel = SetVelocitySphereModifier {
                center: writer.lit(Vec3::ZERO).expr(),
                speed: writer.lit(0.18_f32).uniform(writer.lit(0.55_f32)).expr(),
            };
            let init_lifetime = SetAttributeModifier::new(
                Attribute::LIFETIME,
                writer.lit(2.8_f32).uniform(writer.lit(5.6_f32)).expr(),
            );
            let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0_f32).expr());
            let init_size = SetAttributeModifier::new(
                Attribute::SIZE,
                writer.lit(0.045_f32).uniform(writer.lit(0.075_f32)).expr(),
            );
            let drift = AccelModifier::new(writer.lit(Vec3::new(0.05, 0.14, -0.04)).expr());
            let drag = LinearDragModifier::new(writer.lit(0.45_f32).expr());

            let mut grad: bevy_hanabi::Gradient<Vec4> = bevy_hanabi::Gradient::new();
            grad.add_key(0.0, Vec4::new(1.8, 2.2, 0.6, 0.0));
            grad.add_key(0.25, Vec4::new(2.4, 2.8, 0.85, 0.92));
            grad.add_key(0.65, Vec4::new(1.9, 2.3, 0.65, 0.78));
            grad.add_key(1.0, Vec4::new(1.2, 1.4, 0.4, 0.0));

            let module = writer.finish();
            effects.add(
                EffectAsset::new(ff_cap, SpawnerSettings::rate(ff_rate.into()), module)
                    .with_name("wono_fireflies")
                    .init(init_pos)
                    .init(init_vel)
                    .init(init_lifetime)
                    .init(init_age)
                    .init(init_size)
                    .update(drift)
                    .update(drag)
                    .render(ColorOverLifetimeModifier::new(grad))
                    .render(OrientModifier {
                        mode: OrientMode::ParallelCameraDepthPlane,
                        rotation: None,
                    }),
            )
        };

        // 3. Cave Spores & Damp Mist Dust (World 5 underground & World 2 cave)
        let cave_spores_handle = {
            let writer = ExprWriter::new();
            let init_pos = SetPositionSphereModifier {
                center: writer.lit(Vec3::new(0.0, 2.1, 0.0)).expr(),
                radius: writer.lit(11.0_f32).expr(),
                dimension: ShapeDimension::Volume,
            };
            let init_vel = SetVelocitySphereModifier {
                center: writer.lit(Vec3::ZERO).expr(),
                speed: writer.lit(0.08_f32).uniform(writer.lit(0.28_f32)).expr(),
            };
            let init_lifetime = SetAttributeModifier::new(
                Attribute::LIFETIME,
                writer.lit(3.2_f32).uniform(writer.lit(6.5_f32)).expr(),
            );
            let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0_f32).expr());
            let init_size = SetAttributeModifier::new(
                Attribute::SIZE,
                writer.lit(0.05_f32).uniform(writer.lit(0.09_f32)).expr(),
            );
            let buoyancy = AccelModifier::new(writer.lit(Vec3::new(0.02, -0.05, 0.03)).expr());
            let drag = LinearDragModifier::new(writer.lit(0.6_f32).expr());

            let mut grad: bevy_hanabi::Gradient<Vec4> = bevy_hanabi::Gradient::new();
            grad.add_key(0.0, Vec4::new(0.68, 0.78, 0.84, 0.0));
            grad.add_key(0.3, Vec4::new(0.72, 0.82, 0.88, 0.42));
            grad.add_key(0.75, Vec4::new(0.65, 0.76, 0.82, 0.34));
            grad.add_key(1.0, Vec4::new(0.55, 0.65, 0.72, 0.0));

            let module = writer.finish();
            effects.add(
                EffectAsset::new(spore_cap, SpawnerSettings::rate(spore_rate.into()), module)
                    .with_name("wono_cave_spores")
                    .init(init_pos)
                    .init(init_vel)
                    .init(init_lifetime)
                    .init(init_age)
                    .init(init_size)
                    .update(buoyancy)
                    .update(drag)
                    .render(ColorOverLifetimeModifier::new(grad))
                    .render(OrientModifier {
                        mode: OrientMode::ParallelCameraDepthPlane,
                        rotation: None,
                    }),
            )
        };

        // 4. Warm Lantern / Ritual Embers (shared EffectAsset across worlds)
        let ember_handle = {
            let writer = ExprWriter::new();
            let init_pos = SetPositionSphereModifier {
                center: writer.lit(Vec3::ZERO).expr(),
                radius: writer.lit(0.55_f32).expr(),
                dimension: ShapeDimension::Volume,
            };
            let init_vel = SetVelocitySphereModifier {
                center: writer.lit(Vec3::ZERO).expr(),
                speed: writer.lit(0.25_f32).uniform(writer.lit(0.65_f32)).expr(),
            };
            let init_lifetime = SetAttributeModifier::new(
                Attribute::LIFETIME,
                writer.lit(1.2_f32).uniform(writer.lit(2.6_f32)).expr(),
            );
            let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0_f32).expr());
            let init_size = SetAttributeModifier::new(
                Attribute::SIZE,
                writer.lit(0.032_f32).uniform(writer.lit(0.055_f32)).expr(),
            );
            let updraft = AccelModifier::new(writer.lit(Vec3::new(0.08, 0.85, -0.05)).expr());
            let drag = LinearDragModifier::new(writer.lit(0.35_f32).expr());

            let mut grad: bevy_hanabi::Gradient<Vec4> = bevy_hanabi::Gradient::new();
            grad.add_key(0.0, Vec4::new(3.6, 1.35, 0.25, 0.95));
            grad.add_key(0.45, Vec4::new(2.6, 0.65, 0.12, 0.72));
            grad.add_key(1.0, Vec4::new(0.9, 0.22, 0.06, 0.0));

            let module = writer.finish();
            effects.add(
                EffectAsset::new(ember_cap, SpawnerSettings::rate(ember_rate.into()), module)
                    .with_name("wono_embers")
                    .init(init_pos)
                    .init(init_vel)
                    .init(init_lifetime)
                    .init(init_age)
                    .init(init_size)
                    .update(updraft)
                    .update(drag)
                    .render(ColorOverLifetimeModifier::new(grad))
                    .render(OrientModifier {
                        mode: OrientMode::ParallelCameraDepthPlane,
                        rotation: None,
                    }),
            )
        };

        commands.spawn((
            Name::new("vfx_rain_emitter"),
            VfxRainEmitter,
            ParticleEffect::new(rain_handle),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Name::new("vfx_firefly_emitter"),
            VfxFireflyEmitter,
            ParticleEffect::new(firefly_handle),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Name::new("vfx_cave_spores_emitter"),
            VfxCaveSporesEmitter,
            ParticleEffect::new(cave_spores_handle),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Name::new("vfx_ember_emitter"),
            VfxEmberEmitter,
            ParticleEffect::new(ember_handle),
            Transform::default(),
            Visibility::Hidden,
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn update_atmospheric_vfx(
        phase: Res<GamePhase>,
        active_world: Res<ActiveWorld>,
        cycle: Option<Res<DayNightCycle>>,
        settings: Res<GraphicsSettings>,
        player_q: Query<&Transform, With<PlayerRoot>>,
        mut rain_q: Query<
            (&mut Transform, &mut Visibility),
            (
                With<VfxRainEmitter>,
                Without<PlayerRoot>,
                Without<VfxFireflyEmitter>,
                Without<VfxCaveSporesEmitter>,
                Without<VfxEmberEmitter>,
            ),
        >,
        mut firefly_q: Query<
            (&mut Transform, &mut Visibility),
            (
                With<VfxFireflyEmitter>,
                Without<PlayerRoot>,
                Without<VfxRainEmitter>,
                Without<VfxCaveSporesEmitter>,
                Without<VfxEmberEmitter>,
            ),
        >,
        mut spores_q: Query<
            (&mut Transform, &mut Visibility),
            (
                With<VfxCaveSporesEmitter>,
                Without<PlayerRoot>,
                Without<VfxRainEmitter>,
                Without<VfxFireflyEmitter>,
                Without<VfxEmberEmitter>,
            ),
        >,
        mut ember_q: Query<
            (&mut Transform, &mut Visibility),
            (
                With<VfxEmberEmitter>,
                Without<PlayerRoot>,
                Without<VfxRainEmitter>,
                Without<VfxFireflyEmitter>,
                Without<VfxCaveSporesEmitter>,
            ),
        >,
    ) {
        let playing = *phase == GamePhase::Playing && settings.quality != GraphicsQuality::Low;
        let player_pos = player_q.single().map_or(Vec3::ZERO, |t| t.translation);
        let is_night = cycle.as_ref().map_or(true, |c| !c.is_daytime());

        let inside_ch1_house = *active_world == ActiveWorld::Chapter1
            && player_pos.x.abs() < 5.4
            && player_pos.z.abs() < 5.4;
        let in_ch2_cave = *active_world == ActiveWorld::Chapter2
            && player_pos.z > 38.0
            && player_pos.x.abs() < 7.5;
        let is_underground = *active_world == ActiveWorld::World5PetilasanGua || in_ch2_cave;

        if let Ok((mut tf, mut vis)) = rain_q.single_mut() {
            let show_rain = playing && !is_underground && !inside_ch1_house;
            *vis = if show_rain {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if show_rain {
                tf.translation = Vec3::new(player_pos.x, player_pos.y + 1.5, player_pos.z);
            }
        }

        if let Ok((mut tf, mut vis)) = firefly_q.single_mut() {
            let show_fireflies = playing
                && !is_underground
                && !inside_ch1_house
                && (is_night || *active_world != ActiveWorld::Chapter1);
            *vis = if show_fireflies {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if show_fireflies {
                tf.translation = player_pos;
            }
        }

        if let Ok((mut tf, mut vis)) = spores_q.single_mut() {
            let show_spores = playing && is_underground;
            *vis = if show_spores {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if show_spores {
                tf.translation = player_pos;
            }
        }

        if let Ok((mut tf, mut vis)) = ember_q.single_mut() {
            let ember_anchor = match *active_world {
                ActiveWorld::Chapter1 => Some(Vec3::new(0.0, 2.35, 5.25)),
                ActiveWorld::Chapter2 => Some(Vec3::new(-7.2, 0.85, -3.5)),
                ActiveWorld::World3DukuhSela => Some(Vec3::new(0.0, 1.65, 2.0)),
                ActiveWorld::World4MenaraApi => Some(Vec3::new(0.0, 9.2, 34.0)),
                ActiveWorld::World5PetilasanGua => Some(Vec3::new(0.0, 1.35, 36.0)),
                ActiveWorld::World6PuncakSura => Some(Vec3::new(0.0, 5.8, 38.0)),
            };
            if playing {
                if let Some(pos) = ember_anchor {
                    tf.translation = pos;
                    *vis = Visibility::Visible;
                } else {
                    *vis = Visibility::Hidden;
                }
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }
}

/// Android-safe pooled atmospheric VFX (zero compute-shader / RenderDevice startup crash
/// on Android NativeActivity & Mali GPUs, zero per-frame allocations, zero memory leaks).
#[cfg(target_os = "android")]
mod android_pooled_vfx {
    use crate::player::PlayerRoot;
    use crate::{ActiveWorld, GamePhase, GraphicsQuality, GraphicsSettings};
    use bevy::light::NotShadowCaster;
    use bevy::prelude::*;

    pub struct VfxPlugin;

    impl Plugin for VfxPlugin {
        fn build(&self, app: &mut App) {
            app.add_systems(Startup, setup_android_vfx_pool)
                .add_systems(Update, update_android_vfx_pool);
        }
    }

    #[derive(Component)]
    struct AndroidAtmosphereMote {
        phase: f32,
        radius: f32,
        height_offset: f32,
        speed: f32,
    }

    fn setup_android_vfx_pool(
        mut commands: Commands,
        mut meshes: ResMut<Assets<Mesh>>,
        mut materials: ResMut<Assets<StandardMaterial>>,
    ) {
        let mote_mesh = meshes.add(Sphere::new(0.032).mesh().ico(1).unwrap_or_else(|_| Mesh::from(Cuboid::new(0.04, 0.04, 0.04))));
        let firefly_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 1.0, 0.45, 0.9),
            emissive: LinearRgba::rgb(2.2, 2.5, 0.6),
            unlit: true,
            ..default()
        });

        for i in 0..20_u32 {
            let fi = i as f32;
            commands.spawn((
                Mesh3d(mote_mesh.clone()),
                MeshMaterial3d(firefly_mat.clone()),
                NotShadowCaster,
                Transform::default(),
                Visibility::Hidden,
                AndroidAtmosphereMote {
                    phase: fi * 1.37,
                    radius: 3.0 + (fi % 5.0) * 2.1,
                    height_offset: 0.7 + (fi % 4.0) * 0.65,
                    speed: 0.35 + (fi % 3.0) * 0.14,
                },
            ));
        }
    }

    fn update_android_vfx_pool(
        time: Res<Time>,
        phase: Res<GamePhase>,
        active_world: Res<ActiveWorld>,
        settings: Res<GraphicsSettings>,
        player_q: Query<&Transform, With<PlayerRoot>>,
        mut motes: Query<(&AndroidAtmosphereMote, &mut Transform, &mut Visibility), Without<PlayerRoot>>,
    ) {
        let show = *phase == GamePhase::Playing && settings.quality != GraphicsQuality::Low;
        let p_pos = player_q.single().map_or(Vec3::ZERO, |t| t.translation);
        let inside_house = *active_world == ActiveWorld::Chapter1
            && p_pos.x.abs() < 5.4
            && p_pos.z.abs() < 5.4;
        let visible = show && !inside_house;
        let t = time.elapsed_secs();

        for (mote, mut tf, mut vis) in &mut motes {
            *vis = if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if visible {
                let a = mote.phase + t * mote.speed;
                tf.translation = Vec3::new(
                    p_pos.x + a.cos() * mote.radius,
                    p_pos.y + mote.height_offset + (a * 1.7).sin() * 0.42,
                    p_pos.z + a.sin() * mote.radius,
                );
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
pub use desktop_hanabi::VfxPlugin;

#[cfg(target_os = "android")]
pub use android_pooled_vfx::VfxPlugin;
