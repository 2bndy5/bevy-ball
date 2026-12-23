# Putt part 2a (watermill) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Hole 4, "Watermill": a river carries the ball to a water wheel that lifts it to the upper green, or past it to a longer way round.

**Architecture:** A `river` brush pushes and floats balls and pushes paddles; a `water_wheel` point entity becomes a freely hinged body whose shape and look come from a Blender model. Both live in `src/machines/`, outside putt, so other mini-games can use them. The course itself stays in the `.map`.

**Tech Stack:** Rust, Bevy 0.20.1, avian3d 0.8, bevy_trenchbroom 0.16, Blender (only to change the model), nushell scripts.

**Spec:** `docs/superpowers/specs/2026-12-22-putt-design.md`, part 2. This plan covers the Blender pipeline, river, wheel and one hole; the windmill, tunnels and combined hole get their own plan.

## Global Constraints

- The wheel turns freely on a hinge, driven only by the river: no scripted motion, no motor. Hitting its lane is enough; timing isn't needed.
- A machine never leaves the player stuck: every trial shot ends lifted or downstream within 20 s (a ball counts as jammed after 30 s).
- Keep from the experiment: the curved stone apron on the rising side, and paddles that slope sideways.
- `models/*.blend` is the original; `nur models` exports `assets/models/*.glb`; both are committed. Objects named `col_*` are the physics shapes and are never drawn.
- Python only inside Blender, with no pip packages. Other dev scripts are nushell.
- Part 3 puts every ball on the course: never use `.single()` on balls.
- Existing saves load unchanged. "Original" plays exactly as before. Original art and holes only.
- UI text is ASCII. Comments teach the Bevy concept at hand, as in the existing code.
- Never commit `.claude/`. Add files by name, never `git add -A`. Don't push.
- Before each commit: `cargo fmt`, `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`.
- Commit messages end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.

## Review Focus

1. The ball stops moving in the water (against the divider or a bank): it must not come to rest there. (Task 5, counted as stuck)
2. The wheel's model arrives after the level, as on a slow phone connection: no ball is teed off at a hole without its wheel. (Task 2)
3. Leaving or restarting the hole while the wheel turns: no leftover wheel, axle or joint, and no panic. (Task 4)
4. A ball hit hard into the wheel's rim or side: it doesn't get flung off the course. (Task 5, full-power shots)
5. The new hole changes the course: old three-hole totals stay in the save and don't mix with four-hole ones. (Task 5)

## The hole

Map units (64 = 1 m), Z up, river and play along +X. The experiment's side axis is flipped here: its -Z is the map's +Y. Heights are relative to the first green (0).

```text
 y
 300 +--------------------------------------+---------+
     |  upper green (z 60)      cup    ramp | lower   |
     |                                <==== | green   |
  45 +=======[ wheel rolls ball out ]=======+ (z 0)   |
  32 +-------+-----------------------+      |         |
     | tee   | wheel's lane  (wheel) | beach|         |
 -32 | (z 0) |<==== divider ====>    | rises|         |
     |       | open lane             |      |         |
 -96 +-------+-----------------------+------+---------+
     0      384                     820    900      1088   x
```

- River: bed z -64, water top z -19. Wheel: axle at x 560, y 0, z 48. Upper green: z 60.
- Lifted: one or two putts left. Missed: washed up on the lower green, then up the ramp. Par 3.
- These are starting values. Task 5's trials decide the final ones; the lanes, two routes and par stay.

---

### Task 1: "Next hole" when practising

**Files:** Modify `src/minigames/putt/{hud,mod}.rs`; test `src/minigames/putt/tests.rs`

**Interfaces:** Consumes the `NextHole` and `PlayAgain` events. Produces nothing new.

- [ ] **Step 1:** Failing tests: `practising_goes_on_to_the_next_hole` (sink practice hole 1, trigger `NextHole`: `CurrentLevel.index == 1`, the round has one hole with hole 2's par, no strokes, no `PuttCourse`); `the_last_practice_hole_has_no_next` (no "Next hole" button, and `NextHole` changes nothing); `next_is_focused_only_after_sinking` (sunk: Next hole has `DefaultFocus`; out of strokes: Retry has it).
- [ ] **Step 2:** `cargo test --lib putt`. Expected: those three FAIL.
- [ ] **Step 3:** In `next_hole`, without a `PuttCourse`, start a fresh one-player `Round` with the next entry's par and swap to it. The practice scorecard shows Next hole, Retry, Menu in that order.
- [ ] **Step 4:** Run again. Expected: PASS. Commit `feat(putt): next hole when practising`.

### Task 2: Machine models

**Files:** Create `src/machines/mod.rs`; add `models/water_wheel.blend`, `assets/models/water_wheel.glb`, `tools/models/export.py`, and the pending `nurfile` and `.gitattributes` changes; modify `src/lib.rs`, `src/level/mod.rs`, `README.md`

**Interfaces:** Produces `MachinePlugin`; `MachineModels { water_wheel: Handle<Gltf> }` (Resource, loaded at `Startup`); `collision_shape(model: &Gltf, nodes: &Assets<GltfNode>, gltf_meshes: &Assets<GltfMesh>, meshes: &Assets<Mesh>) -> Option<Collider>`: one convex hull per `col_*` node.

- [ ] **Step 1:** Failing tests: `the_wheel_model_has_its_collision_shapes` (load the shipped `.glb` headless, as the experiment does: 14 `col_*` nodes, and a collider whose AABB is 3.2 m ± 0.1 across); `the_menu_waits_for_machine_models` (state stays `Loading` until the model has loaded); `a_missing_model_is_reported` (the on-screen loading error names the file).
- [ ] **Step 2:** `cargo test --lib machines`. Expected: FAIL.
- [ ] **Step 3:** Implement. `start_when_level_sets_load` also waits for `MachineModels`, so no level can start before its machines are ready.
- [ ] **Step 4:** Run again. Expected: PASS. Run `nur models`; expected: exits 0 and the tests still pass. README: how to change a model.
- [ ] **Step 5:** Commit `feat: load machine models made in Blender`.

### Task 3: The river

**Files:** Create `src/machines/river.rs`, `assets/textures/water.png` (from `examples/gen_textures.rs`); modify `src/level/{entities,mod}.rs`

**Interfaces:** Produces `River { angle: f32, speed: f32 }` (solid class, sensor; `angle` in degrees as for `ball_start`, `speed` default 1.6 m/s); `River::flow(&self) -> Vec3`; `Submerged::fraction(ball_y: f32, water_top: f32) -> f32`; `Paddles { count: usize, reach: &'static [f32] }` (Component: what a river pushes on).

- [ ] **Step 1:** Failing tests: `half_a_ball_under_water_is_half` (fraction 0, 0.5 and 1 at the top, middle and bottom); `a_ball_floats` (dropped in still water, after 5 s its centre is within 0.1 m of the surface); `the_river_carries_a_ball` (after 5 s it moves along `flow` at 1.0 to 1.6 m/s); `dry_balls_are_left_alone` (a ball beside or above the river keeps its velocity); `the_river_turns_paddles` (a free hinged body with `Paddles` reaches 0.3 rad/s or more within 10 s).
- [ ] **Step 2:** `cargo test --lib river`. Expected: FAIL.
- [ ] **Step 3:** Implement in `FixedUpdate`, with the experiment's formulas and values: `BALL_FLOATS` 0.5, `BALL_DRAG` 3.0, `PADDLE_DRAG` 0.35. A point is in the river if its collider contains it; the water's top is the top of that collider's AABB. Water is drawn see-through (alpha 0.45), and its texture drifts downstream with `uv_transform` so the flow is visible.
- [ ] **Step 4:** Run again. Expected: PASS. Commit `feat: rivers that carry balls and push paddles`.

### Task 4: The water wheel

**Files:** Create `src/machines/water_wheel.rs`; modify `src/level/{entities,mod}.rs`, `src/ball.rs`

**Interfaces:** Consumes `MachineModels`, `collision_shape`, `Paddles`. Produces `WaterWheel` (point class, `base(Transform, Visibility)`, `model("models/water_wheel.glb")`); at angle 0 the bottom of the wheel moves along the map's +X.

- [ ] **Step 1:** Failing tests: `a_wheel_only_turns_about_its_axle` (after 20 s in a river its centre moved under 1 cm, its axis tilted under 1 degree, and its bottom moves downstream); `a_wheel_goes_away_with_its_level` (despawn the `LevelRoot`: no wheel, axle or `RevoluteJoint` left, and 10 more updates don't panic); `collision_shapes_are_not_drawn` (no `col_*` entity under the wheel once its scene is ready).
- [ ] **Step 2:** `cargo test --lib water_wheel`. Expected: FAIL.
- [ ] **Step 3:** Implement as an observer on `Add` of `WaterWheel`: dynamic body, density 0.35, friction 0.3, angular damping 0.1, a static axle and a `RevoluteJoint`, all under the level root. The wheel starts at its usual speed, so the first shot meets a working wheel. `WallBounce` applies to static bodies only: a ball mustn't bounce off a paddle.
- [ ] **Step 4:** Run again. Expected: PASS. Commit `feat: a water wheel turned by the river`.

### Task 5: Hole 4 and its trials

**Files:** Create `tools/levels/putt/04_watermill.nu`, `assets/levels/putt/04_watermill.map`, `src/machines/trials.rs` (test only); modify `tools/brush.nu`, `assets/levels/putt/set.ron`, `src/level/validate.rs`, `nurfile`

**Interfaces:** Consumes Tasks 3 and 4. Produces `prism-y [corners: list, y0: number, y1: number, texture: string]` in `brush.nu` (an [x z] outline stretched along Y, for the apron and beach); `nur trials`; the set entry `(file: "04_watermill.map", title: "Watermill", rules: Putt(par: 3))`.

- [ ] **Step 1:** The trial harness loads the *shipped* `.map` headless through `LevelPlugin`, with the real putt ball (`ball_bundle` plus `surface()`), and reports `Lifted`, `Downstream` or `Stuck` (at rest in the water, off the course, or over 20 s). If the map can't be loaded without a renderer, build its colliders from the `quake-map` text instead.
- [ ] **Step 2:** Failing tests: `the_wheel_lifts_balls_in_its_lane` and `the_open_lane_goes_past_the_wheel` (12 shots each, all as named); `nothing_gets_stuck` (12 shots at the divider: none `Stuck`); `both_routes_reach_the_cup` (scripted putts from where a lifted and a missed ball stop sink within 10 strokes). Plus `every_trial_shot`, `#[ignore]`d, run by `nur trials`: 5 aims per lane and 5 at the divider, 6 powers including full, 6 wheel angles, 540 shots, on half the cores.
- [ ] **Step 3:** `cargo test --lib trials`. Expected: FAIL (no map yet).
- [ ] **Step 4:** Write the hole as drawn above. The divider has a pointed nose upstream, and stays clear of the wheel's side disc, which reaches y -32.
- [ ] **Step 5:** Run `nur trials` and tune until all 180 wheel-lane shots are lifted, all 180 open-lane shots go downstream, and none of the 540 is stuck. Try fixes for pinned balls in this order: a lower bed under the wheel's falling side; a shorter paddle reach (in Blender, then `nur models`); a weaker `PADDLE_DRAG`. Change one thing at a time.
- [ ] **Step 6:** `cargo test --lib`. Expected: PASS, with the everyday trials under 20 s. `validate.rs` also checks that a map with a `water_wheel` has a `river`.
- [ ] **Step 7:** Commit `feat(putt): the Watermill hole`.

### Task 6: Menus, phone pass and docs

**Files:** Modify `src/menu/{stats,level_select}.rs`, `README.md`, `docs/backlog.md`, the design; delete `examples/water_wheel.rs`

- [ ] **Step 1:** Failing test: `the_stats_list_scrolls` (its content node has `ScrollArea` and `Overflow::scroll_y()`, and focusing the last row scrolls it into view); `dragging_scrolls_without_pressing` (a drag on a row moves the list and opens no top ten).
- [ ] **Step 2:** `cargo test --lib menu`. Expected: FAIL.
- [ ] **Step 3:** Implement with Bevy's own `ScrollArea`, which handles the mouse wheel, and its `ScrollIntoView` event for focus. It doesn't scroll by finger, so add an `On<Pointer<Drag>>` observer; a drag mustn't also press the row it started on. Give level select the same only if the fourth hole doesn't fit at 844x390.
- [ ] **Step 4:** Run again. Expected: PASS.
- [ ] **Step 5:** Browser pass at 844x390 with touch: the wheel route, the open-lane route, panning around the wheel, the four-hole scorecard, stats scrolling, and practice "Next hole". Look for walls hiding the ball, and check that it runs smoothly.
- [ ] **Step 6:** Delete the experiment (its trials now run on the real hole). Update the README, the backlog and the design's part 2 status.
- [ ] **Step 7:** Commit `feat(putt): scrolling stats, and docs for the watermill`.
