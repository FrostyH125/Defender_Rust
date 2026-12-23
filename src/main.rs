// MAJOR CHANGE NUMBER ONE: make it so that you select what kind of resource you want per gatherer, but dont actually select which ones to gather, theyll be more or less automatic
//  - make it so buttons only have to match on characters and not objects
//  - make the grass actions and the tree actions not push a list of selected objects
//  - change the gatherer to automatically find new objects instead of going off of a list
//  - the only way to manage which resources and where the gatherer is gathering is to move the gatherer and then click an action button
// 
// MAJOR CHANGE NUMBER TWO: only 3 kinds of fighters: Sword, Mage, and Archer. They gain xp and level up as they kill enemies, and can evolve later into one of 2 paths.
//  these fighters auto attack, but can be set to target close, closest to monolith, or strongest.
//  maybe add that retreat button where they go far away from any enemy
// MAJOR CHANGE NUMBER THREE: add towers that auto attack enemies, also with targeting options.

use crate::{
    ZoomSizes::{FiveX, FourX, SevenX, SixX, ThreeX, TwoX},
    entities::{
        characters::{enemies::slime::Slime, gatherer::Gatherer},
        entity_manager::EntityManager,
    },
    map::tile_map::TileMap,
    systems::{
        action_button_manager::ActionButtonManager,
        character_action_manager::CharacterActionManager, day_night_cycle::DayNightCycle,
        entity_selecting_manager::EntitySelectingManager, lights::Lights, select_rect::SelectRect,
        visual_effects_manager::VisualEffectsManager,
    },
    utils::{
        direction_utils::ORTHOGONAL_DELTAS,
        mouse_utils::{self, mouse_world_coords},
        pathfinding::PathFinder,
    },
};
use rand::rngs::ThreadRng;
use raylib::{
    RaylibHandle, RaylibThread, camera::Camera2D, color::Color, drawing::{RaylibDraw, RaylibMode2DExt, RaylibShaderModeExt, RaylibTextureModeExt}, ffi::KeyboardKey, math::{Rectangle, Vector2}, shaders::RaylibShader, text::Font, texture::{RaylibTexture2D, RenderTexture2D, Texture2D},
};
use zander_game_core_rs::{
    raylib::sprite::Sprite,
    system::{input_handler::InputState, sprite_particle_system::SpriteParticleSystem},
};

pub mod entities;
pub mod map;
pub mod systems;
pub mod utils;

// for when you come back, simply add a simple sword fighter to the game, any issues arising in this way will be naturally solvable

//      FEATURE IMPLEMENTATION:
//          When multiple characters are selected for move, move them to the nearest proper square that isnt occupied in a square
//          grass visual upon disappearing, maybe extra particles or something, maybe just draw the anim with a shear making it fall down, maybe both
//          draw grass with a shear when its hit
//          add slash vfx
//          make shadows not appear so suddenly at night, even if they ease into the position quickly, would still be better
//          add clouds
//          gather all button
//          wobble shader effect on the action buttons
//          cool shader for background instead of no tiles -> use that one steam tool it was sick
//          ALL the sounds from the github repo
//          On hit visual for characters
//          retreat button with a special character retreated state
//          all non fighter characters will hide away at night, meaning the only way to generate spirit at night is from killing enemies
//          as opposed to the devotees generating spirit during the day
//          upgrade from monolith thing that let you heal characters in a circle
//          upgrade from monolith to move all characters to center for reinforcements or something
//          "in combat, can't move" message when trying to move a fighter whilst in combat
//          also disable moving characters at night, only able to retreat temporarily and help them out with special abilities
//          EnemyState::RunningAway for running away at the end of night time
//          eventually, the game will show you which enemies are where before the night happens, or maybe during a special placement phase
//          in this placement phase player will also see detection range of every fighter
//          this will allow you to place your fighters in the best possible spots and watch things unfold
//
//      BUGFIX:
//          make the tile map creation return a result and keep remaking the map until it produces a valid one, as a last resort fail safe
//
//      FIGHTER IMPLEMENTATION
//          Also make sure the underlying fighter list of enemies is working as expected, especially for multiple fighters
pub const TILE_SIZE: f32 = 8.0;

/// contains values and structs that provide services or critical fields for operation
pub struct GameContext {
    total_game_time: f32,
    dt: f32,
    logical_window_width: u32,
    logical_window_height: u32,
    v_width: u32,
    v_height: u32,
    lights: Lights,
    camera: Camera2D,
    day_night_cycle: DayNightCycle,
    input_state: InputState,
    rng: ThreadRng,
    texture: Texture2D,
    path_finder: PathFinder,
    update_rect: Rectangle,
    particle_system: SpriteParticleSystem,
    character_action_manager: CharacterActionManager,
    visual_effects_manager: VisualEffectsManager,
    damage_number_font: Font
}

fn main() {
    // what the game is pretending the game is running at,
    // to be honest, ideally this will never change unless aspect ratio changes
    let logical_window_width = 1920;
    let logical_window_height = 1080;

    // what the game will stretch the render target to, to fill the screen
    let actual_window_width = 1920;
    let actual_window_height = 1080;

    let mut current_zoom = ZoomSizes::FiveX;
    let v_width = current_zoom.v_width(logical_window_width);
    let v_height = current_zoom.v_height(logical_window_height);

    let (mut rl, thread) = raylib::init()
        .size(actual_window_width as i32, actual_window_height as i32)
        .title("Defender_Rust")
        .build();

    let texture = rl.load_texture(&thread, "Tileset.png").unwrap();
    let camera = Camera2D {
        offset: Vector2 {
            x: v_width as f32 / 2.0,
            y: v_height as f32 / 2.0,
        },
        target: Vector2 {
            x: v_width as f32 / 2.0,
            y: v_height as f32 / 2.0,
        },
        rotation: 0.0,
        zoom: 1.0,
    };

    let mut select_rect = SelectRect::new();
    let mut camera_pos = camera.target;
    let mut entity_selecting_manager = EntitySelectingManager::new();
    let mut action_button_manager = ActionButtonManager::new();
    let map_width = 500;
    let map_height = 500;

    let mut game_context = GameContext {
        dt: 0.0,
        total_game_time: 0.0,
        logical_window_width,
        logical_window_height,
        v_width,
        v_height,
        camera,
        texture,
        lights: Lights::new(),
        rng: rand::rng(),
        day_night_cycle: DayNightCycle::new(),
        input_state: InputState::new(),
        path_finder: PathFinder::new(map_width, map_height),
        particle_system: SpriteParticleSystem::new(1000),
        update_rect: Rectangle::default(),
        character_action_manager: CharacterActionManager::new(),
        visual_effects_manager: VisualEffectsManager::new(),
        damage_number_font: rl.load_font(&thread, "SourceCodePro-Bold.ttf").unwrap()
    };

    let mut map = TileMap::generate_map(map_width, map_height, &mut game_context);
    let mut entity_manager = EntityManager::new(map.map_dimensions);

    let mut shadow_fix_shader = rl.load_shader(&thread, None, Some("object_rt_shadow_fix.frag"));

    // CH OBJ SHADER
    let mut entity_shader = rl.load_shader(&thread, None, Some("entity_shader.frag"));
    let entity_shader_red_tint_loc = entity_shader.get_shader_location("red_tint");
    let entity_shader_blue_tint_loc = entity_shader.get_shader_location("blue_tint");
    let entity_shader_brightness_modifier_loc =
        entity_shader.get_shader_location("brightness_modifier");
    let entity_shader_camera_target_loc = entity_shader.get_shader_location("cameraTarget");
    let entity_shader_camera_offset_loc = entity_shader.get_shader_location("cameraOffset");
    let entity_shader_render_target_res_loc = entity_shader.get_shader_location("renderTargetRes");
    let entity_shader_light_count_loc = entity_shader.get_shader_location("lightCount");

    // GROUND SHADER
    let mut ground_shader = rl.load_shader(&thread, None, Some("ground_shader.frag"));
    let ground_shader_red_tint_loc = ground_shader.get_shader_location("red_tint");
    let ground_shader_blue_tint_loc = ground_shader.get_shader_location("blue_tint");
    let ground_shader_brightness_modifier_loc =
        ground_shader.get_shader_location("brightness_modifier");
    let ground_shader_camera_target_loc = ground_shader.get_shader_location("cameraTarget");
    let ground_shader_camera_offset_loc = ground_shader.get_shader_location("cameraOffset");
    let ground_shader_render_target_res_loc = ground_shader.get_shader_location("renderTargetRes");
    let ground_shader_light_count_loc = ground_shader.get_shader_location("lightCount");

    let (mut ground_render_textures, mut entity_render_textures) = set_render_textures(
        &mut rl,
        &thread,
        game_context.logical_window_width,
        game_context.logical_window_height,
    );

    let mut ui_rt = rl
        .load_render_texture(&thread, logical_window_width, logical_window_height)
        .unwrap();

    rl.set_target_fps(60);
    rl.disable_cursor();

    //
    // DEBUG START
    //
    
    entity_manager.add_character(Gatherer::new(Vector2::new(100.0 as f32, 104.0)));

    //entity_manager.add_character(Slime::new(Vector2::new(120.0, 104.0)));

    //
    // DEBUG END
    //

    while !rl.window_should_close() {
        game_context.dt = rl.get_frame_time();
        game_context.total_game_time = rl.get_time() as f32;

        let dt = game_context.dt;

        // update input first
        handle_input_and_update_camera(
            logical_window_width,
            logical_window_height,
            &mut current_zoom,
            &mut rl,
            camera,
            &mut select_rect,
            &mut camera_pos,
            &mut game_context,
        );

        //--UPDATE BEGINS HERE--//

        // update map first
        map.update(dt);

        // entity selecting manager updated next in order to properly maintain good order with
        // select modes
        entity_selecting_manager.update(&mut rl);

        // with proper select modes, can now update entity manager itself
        entity_manager.update(
            &mut map,
            &mut game_context,
            &mut entity_selecting_manager,
            &select_rect,
            &mut action_button_manager,
            current_zoom.zoom(),
        );

        // resolve the possibly queued actions from the entity manager update
        game_context
            .character_action_manager
            .resolve_actions(&mut entity_manager.characters);

        // vfx next since the particle system could be used by the buttons and i want it to be snappy and smooth
        game_context.particle_system.update(dt);
        game_context.visual_effects_manager.update_effects(dt);

        // this just updates the values used for the shaders, so order is much less important
        game_context.day_night_cycle.update(dt, &mut rl);

        set_shader_values(
            current_zoom,
            &game_context,
            &game_context.lights,
            &mut entity_shader,
            entity_shader_red_tint_loc,
            entity_shader_blue_tint_loc,
            entity_shader_brightness_modifier_loc,
            entity_shader_camera_target_loc,
            entity_shader_camera_offset_loc,
            entity_shader_render_target_res_loc,
            entity_shader_light_count_loc,
            &mut ground_shader,
            ground_shader_red_tint_loc,
            ground_shader_blue_tint_loc,
            ground_shader_brightness_modifier_loc,
            ground_shader_camera_target_loc,
            ground_shader_camera_offset_loc,
            ground_shader_render_target_res_loc,
            ground_shader_light_count_loc,
        );

        let current_ground_rt = &mut ground_render_textures[current_zoom as usize];
        let current_object_and_character_rt = &mut entity_render_textures[current_zoom as usize];
        //--UPDATE ENDS HERE--//

        //--DRAWING BEINGS HERE--//
        let mut d = rl.begin_drawing(&thread);

        {
            let mut ground_rt = d.begin_texture_mode(&thread, current_ground_rt);
            ground_rt.clear_background(Color::DARKCYAN);

            {
                let mut cam = ground_rt.begin_mode2D(game_context.camera);

                let mut shader = cam.begin_shader_mode(&mut ground_shader);

                map.draw(&mut shader, &game_context);

                game_context
                    .particle_system
                    .draw(&mut shader, &game_context.texture);
            } // end camera drawing
        } // end ground rt drawing

        {
            let mut object_rt = d.begin_texture_mode(&thread, current_object_and_character_rt);

            object_rt.clear_background(Color::BLANK);

            {
                let mut cam = object_rt.begin_mode2D(game_context.camera);

                {
                    let mut shader = cam.begin_shader_mode(&mut entity_shader);

                    entity_manager.draw(
                        &map.map_object_grid,
                        &mut shader,
                        &game_context.texture,
                        game_context.day_night_cycle.current_shadow_shear,
                        game_context.day_night_cycle.current_shadow_scale,
                    );

                    select_rect.draw(&mut shader);
                    action_button_manager.draw(&mut shader, &game_context);

                    mouse_utils::draw_mouse(
                        &mut shader,
                        mouse_utils::mouse_world_coords(&game_context),
                        &game_context.texture,
                    );
                } // end shader drawing
            } // end camera drawing
        } // end object rt drawing

        {
            let ui_rt_width = ui_rt.texture.width;
            let mut ui_rt_draw_handle = d.begin_texture_mode(&thread, &mut ui_rt);
            ui_rt_draw_handle.clear_background(Color::BLANK);

            game_context
                .visual_effects_manager
                .draw_ui_effects(&mut ui_rt_draw_handle, &game_context, ui_rt_width);
        }

        let source_rec = Rectangle::new(
            0.0,
            0.0,
            current_ground_rt.texture.width as f32,
            -current_ground_rt.texture.height as f32, // Negative height flips it right-side up
        );

        let dest_rec = Rectangle::new(
            0.0,
            0.0,
            actual_window_width as f32,
            actual_window_height as f32,
        );
        let origin = Vector2::new(0.0, 0.0);

        d.draw_texture_pro(
            current_ground_rt,
            source_rec,
            dest_rec,
            origin,
            0.0,
            Color::WHITE,
        );

        {
            let mut shadow_fix_shader_handle = d.begin_shader_mode(&mut shadow_fix_shader);

            shadow_fix_shader_handle.draw_texture_pro(
                current_object_and_character_rt,
                source_rec,
                dest_rec,
                origin,
                0.0,
                Color::WHITE,
            );
        }

        let source_rec = Rectangle::new(
            0.0,
            0.0,
            ui_rt.texture.width as f32,
            -ui_rt.texture.height as f32,
        );

        d.draw_texture_pro(&ui_rt, source_rec, dest_rec, origin, 0.0, Color::WHITE);

        game_context.day_night_cycle.draw_dbg(&mut d);
        entity_selecting_manager.draw(&mut d);
        //--DRAWING ENDS HERE--//
    }
}

// yes this is absolutely a ridiculous function but i wanted this hidden away because its disgusting and only one time use
#[inline]
fn set_shader_values(
    current_zoom: ZoomSizes,
    game_context: &GameContext,
    lights: &Lights,
    entity_shader: &mut raylib::prelude::Shader,
    entity_shader_red_tint_loc: i32,
    entity_shader_blue_tint_loc: i32,
    entity_shader_brightness_modifier_loc: i32,
    entity_shader_camera_target_loc: i32,
    entity_shader_camera_offset_loc: i32,
    entity_shader_render_target_res_loc: i32,
    entity_shader_light_count_loc: i32,
    ground_shader: &mut raylib::prelude::Shader,
    ground_shader_red_tint_loc: i32,
    ground_shader_blue_tint_loc: i32,
    ground_shader_brightness_modifier_loc: i32,
    ground_shader_camera_target_loc: i32,
    ground_shader_camera_offset_loc: i32,
    ground_shader_render_target_res_loc: i32,
    ground_shader_light_count_loc: i32,
) {
    entity_shader.set_shader_value(
        entity_shader_red_tint_loc,
        game_context.day_night_cycle.red_tint,
    );
    entity_shader.set_shader_value(
        entity_shader_blue_tint_loc,
        game_context.day_night_cycle.blue_tint,
    );
    entity_shader.set_shader_value(
        entity_shader_brightness_modifier_loc,
        game_context.day_night_cycle.brightness_modifier,
    );

    entity_shader.set_shader_value(entity_shader_camera_target_loc, game_context.camera.target);
    entity_shader.set_shader_value(entity_shader_camera_offset_loc, game_context.camera.offset);
    entity_shader.set_shader_value(
        entity_shader_render_target_res_loc,
        Vector2::new(
            current_zoom.v_width(game_context.logical_window_width) as f32,
            current_zoom.v_height(game_context.logical_window_height) as f32,
        ),
    );

    entity_shader.set_shader_value(
        entity_shader_light_count_loc,
        lights.all_lights.iter().count() as i32,
    );

    ground_shader.set_shader_value(
        ground_shader_red_tint_loc,
        game_context.day_night_cycle.red_tint,
    );
    ground_shader.set_shader_value(
        ground_shader_blue_tint_loc,
        game_context.day_night_cycle.blue_tint,
    );
    ground_shader.set_shader_value(
        ground_shader_brightness_modifier_loc,
        game_context.day_night_cycle.brightness_modifier,
    );

    ground_shader.set_shader_value(ground_shader_camera_target_loc, game_context.camera.target);
    ground_shader.set_shader_value(ground_shader_camera_offset_loc, game_context.camera.offset);
    ground_shader.set_shader_value(
        ground_shader_render_target_res_loc,
        Vector2::new(
            current_zoom.v_width(game_context.logical_window_width) as f32,
            current_zoom.v_height(game_context.logical_window_height) as f32,
        ),
    );

    ground_shader.set_shader_value(
        ground_shader_light_count_loc,
        lights.all_lights.iter().count() as i32,
    );

    for (i, light) in lights.all_lights.iter().enumerate() {
        let current_light = light.1;
        let light_pos = current_light.position;
        let light_color = current_light.color;
        let light_intensity = current_light.intensity;
        let light_radius = current_light.radius;

        let entity_light_position_loc =
            entity_shader.get_shader_location(&format!("lightPosition[{i}]"));
        let entity_light_color_loc = entity_shader.get_shader_location(&format!("lightColor[{i}]"));
        let entity_light_intensity_loc =
            entity_shader.get_shader_location(&format!("lightIntensity[{i}]"));
        let entity_light_radius_loc =
            entity_shader.get_shader_location(&format!("lightRadius[{i}]"));

        let ground_light_position_loc =
            ground_shader.get_shader_location(&format!("lightPosition[{i}]"));
        let ground_light_color_loc = ground_shader.get_shader_location(&format!("lightColor[{i}]"));
        let ground_light_intensity_loc =
            ground_shader.get_shader_location(&format!("lightIntensity[{i}]"));
        let ground_light_radius_loc =
            ground_shader.get_shader_location(&format!("lightRadius[{i}]"));

        entity_shader.set_shader_value(entity_light_position_loc, light_pos);
        entity_shader.set_shader_value(entity_light_color_loc, light_color);
        entity_shader.set_shader_value(entity_light_intensity_loc, light_intensity);
        entity_shader.set_shader_value(entity_light_radius_loc, light_radius);

        ground_shader.set_shader_value(ground_light_position_loc, light_pos);
        ground_shader.set_shader_value(ground_light_color_loc, light_color);
        ground_shader.set_shader_value(ground_light_intensity_loc, light_intensity);
        ground_shader.set_shader_value(ground_light_radius_loc, light_radius);
    }
}

#[inline]
fn handle_input_and_update_camera(
    window_width_target: u32,
    window_height_target: u32,
    current_zoom: &mut ZoomSizes,
    rl: &mut RaylibHandle,
    camera: Camera2D,
    select_rect: &mut SelectRect,
    camera_pos: &mut Vector2,
    game_context: &mut GameContext,
) {
    game_context.input_state.update(rl, camera.zoom);

    if game_context.input_state.left_clicked_once {
        let pos = mouse_world_coords(&*game_context);
        make_mouse_click_particles(pos, &mut game_context.particle_system);
    }

    if game_context.input_state.right_clicked_once {
        let pos = mouse_world_coords(&*game_context);
        make_mouse_right_click_particles(pos, &mut game_context.particle_system);
    }

    select_rect.update(&*game_context);

    if game_context.input_state.middle_roll.abs() >= 1.0 {
        let up = game_context.input_state.middle_roll < 0.0;
        *current_zoom = current_zoom.change_res(up);
        game_context.v_width = current_zoom.v_width(game_context.logical_window_width);
        game_context.v_height = current_zoom.v_height(game_context.logical_window_height);
    }

    if rl.is_key_pressed(KeyboardKey::KEY_Z) {
        *current_zoom = current_zoom.change_res(false);
    } else if rl.is_key_pressed(KeyboardKey::KEY_X) {
        *current_zoom = current_zoom.change_res(true);
    }

    if rl.is_key_down(KeyboardKey::KEY_D) {
        camera_pos.x += game_context.v_width as f32 * game_context.dt;
    }
    if rl.is_key_down(KeyboardKey::KEY_A) {
        camera_pos.x -= game_context.v_width as f32 * game_context.dt;
    }
    if rl.is_key_down(KeyboardKey::KEY_W) {
        camera_pos.y -= game_context.v_width as f32 * game_context.dt;
    }
    if rl.is_key_down(KeyboardKey::KEY_S) {
        camera_pos.y += game_context.v_width as f32 * game_context.dt;
    }

    if game_context.input_state.middle_currently_held {
        camera_pos.x -= game_context.input_state.delta.x
            / (window_width_target as f32 / game_context.v_width as f32);
        camera_pos.y -= game_context.input_state.delta.y
            / (window_height_target as f32 / game_context.v_height as f32);
    }

    // keep cam offset synced no MATTER WHAT THIS WAS PISSING ME OFF FOR A WHILE
    game_context.camera.offset.x = current_zoom.v_width(window_width_target) as f32 / 2.0;
    game_context.camera.offset.y = current_zoom.v_height(window_height_target) as f32 / 2.0;

    // remove any floating points from camera pos

    game_context.camera.target.x = camera_pos.x.round();
    game_context.camera.target.y = camera_pos.y.round();
}

#[repr(usize)]
#[derive(Clone, Copy)]
pub enum ZoomSizes {
    TwoX,
    ThreeX,
    FourX,
    FiveX,
    SixX,
    SevenX,
}

impl ZoomSizes {
    pub fn change_res(self, up: bool) -> Self {
        let current_index = self as usize;

        let add: isize = match up {
            true => -1,
            false => 1,
        };

        let mut idx = (current_index as isize + add) as usize;

        // if you go lower than 0, usize wraps back around, and would wrap back to the other side without this
        if idx > usize::MAX - 1 {
            idx = 0
        }

        return Self::get_zoom_from_index(idx);
    }

    pub fn get_zoom_from_index(idx: usize) -> Self {
        let comp = idx.clamp(0, 5);

        match comp {
            0 => TwoX,
            1 => ThreeX,
            2 => FourX,
            3 => FiveX,
            4 => SixX,
            5 => SevenX,
            _ => panic!(),
        }
    }

    pub fn v_width(self, screen_width: u32) -> u32 {
        return screen_width / (self as u32 + 2);
    }

    pub fn v_height(self, screen_height: u32) -> u32 {
        return screen_height / (self as u32 + 2);
    }

    pub fn zoom(self) -> u32 {
        let zoom = self as u32 + 2;
        return zoom;
    }
}

/// if you change window to a new aspect ratio, youll need to set_render_textures() to accomodate the new
/// aspect ratio otherwise it will shrink or stretch
fn change_window_size(
    rl: &mut RaylibHandle,
    window_width: &mut f32,
    window_height: &mut f32,
    new_width: f32,
    new_height: f32,
) {
    *window_width = new_width;
    *window_height = new_height;
    rl.set_window_size(*window_width as i32, *window_height as i32);
}

/// sets render textures based on a window width target.
/// for example, if you pass in 1920, 1080, the zooms will be based on that
fn set_render_textures(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    window_width_target: u32,
    window_height_target: u32,
) -> ([RenderTexture2D; 6], [RenderTexture2D; 6]) {
    // +2 because it starts at 2x zoom, 1x zoom is never used, otherwise it would be +1

    let rts_1 = std::array::from_fn(|i| {
        rl.load_render_texture(
            thread,
            window_width_target / (i as u32 + 2),
            window_height_target / (i as u32 + 2),
        )
        .unwrap()
    });

    let rts_2 = std::array::from_fn(|i| {
        rl.load_render_texture(
            thread,
            window_width_target / (i as u32 + 2),
            window_height_target / (i as u32 + 2),
        )
        .unwrap()
    });

    return (rts_1, rts_2);
}

pub fn make_mouse_click_particles(click_pos: Vector2, particle_system: &mut SpriteParticleSystem) {
    static CLICK_PARTICLE_SPRITE: Sprite = Sprite::new(48, 1, 2, 1);
    for dir in ORTHOGONAL_DELTAS {
        const SPEED: f32 = 60.0;

        let pos = click_pos + dir.as_vec2() * 2.0;
        let delta = (pos - click_pos).normalized();
        let angle = delta.y.atan2(delta.x);
        let velocity = delta * SPEED;
        let acceleration = -delta * SPEED * 3.0;

        particle_system.emit_ex(
            &CLICK_PARTICLE_SPRITE,
            pos,
            velocity,
            acceleration,
            0.0,
            angle.to_degrees(),
            0.3,
            false,
        );
    }
}

pub fn make_mouse_right_click_particles(
    click_pos: Vector2,
    particle_system: &mut SpriteParticleSystem,
) {
    static CLICK_PARTICLE_SPRITE: Sprite = Sprite::new(48, 4, 2, 1);
    for dir in ORTHOGONAL_DELTAS {
        const SPEED: f32 = 60.0;

        let pos = click_pos + dir.as_vec2() * 2.0;
        let delta = (pos - click_pos).normalized();
        let angle = delta.y.atan2(delta.x);
        let velocity = delta * SPEED;
        let acceleration = -delta * SPEED * 3.0;

        particle_system.emit_ex(
            &CLICK_PARTICLE_SPRITE,
            pos,
            velocity,
            acceleration,
            0.0,
            angle.to_degrees(),
            0.3,
            false,
        );
    }
}
