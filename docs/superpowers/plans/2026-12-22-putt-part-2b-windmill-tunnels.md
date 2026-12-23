# Putt part 2b (windmill and tunnels) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Three more holes: "Windmill" (time your putt past the sails), "Tunnels" (three ways down to the next platform) and "The Works" (windmill, tunnels, river and water wheel in one).

**Architecture:** The windmill is two Blender models: a fixed tower with a gateway through its foot, and sails on a hinge with a *motor*, which pushes balls and can be held up by them. Tunnels are ordinary level blocks with see-through `glass` lids. Anything tall between the camera and the ball fades. The Watermill's trial harness learns to load any hole.

**Tech Stack:** Rust, Bevy 0.20.1, avian3d 0.8, bevy_trenchbroom 0.16, Blender (only to make the models), nushell scripts.

**Spec:** `docs/superpowers/specs/2026-12-22-putt-design.md`, the rest of part 2.

## What the trials for this plan showed

A throwaway physics test, now deleted. Tasks below use these numbers.

- **Sails:** 96 putts per setting, at 3 to 7 m/s. With a motor limit of 0.05 the ball shoved straight through. At 0.2 the sails stopped about 3 in 10, and the ball nearly always came to rest in front of the turning sail. It was truly pinned about once in 96, with the sails stopped: the Watermill's "held" rule already gives that ball back.
- Sails that touch the level jam at once, so they may only collide with balls.
- Sails must be nearly flush with the tower (2 units). A gap wide enough for a ball pins some behind them.
- **Tunnels:** on flat floors balls stop inside. Flat *corners* caught balls however steep the straights were. With straights falling at least 1 in 6 and corners at least 1 in 5, none stopped.

## Global Constraints

- The sails are driven by a hinge motor with a limited torque, never by setting their rotation: the ball can hold them up, and they push the ball.
- Every tunnel and gateway floor falls towards its exit: straights at least 1 in 6, corners at least 1 in 5. Steps along the way only go down.
- The easiest tunnel mouth to hit has the worst exit.
- No machine leaves the player stuck or charges them for it. A trial shot may end anywhere playable, but never at rest inside a tunnel, in the water or against a stopped machine without counting as `jammed()`.
- `models/*.blend` is the original; `nur models` exports `assets/models/*.glb`; both are committed. Objects named `col_*` are physics shapes and are never drawn.
- Python only inside Blender, with no pip packages. Other dev scripts are nushell.
- Part 3 puts every ball on the course: never use `.single()` on balls.
- Existing saves load unchanged. "Original" and holes 1 to 4 play as before: `04_watermill.map` stays byte-identical. Original art and holes only.
- UI text is ASCII. Comments teach the Bevy concept at hand, as in the existing code.
- Never commit `.claude/`. Add files by name, never `git add -A`. Don't push.
- Before each commit: `cargo fmt`, `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`.
- Commit messages end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.

## Review Focus

1. A ball stops between two sails, the player starts aiming, and the next sail hits it: the aim is dropped and the turn waits for the ball to stop again, with no stroke added. (Task 2)
2. The ball rolls out behind the tower, so the tower is between it and the camera: the ball stays visible. (Task 4)
3. A ball hit so softly that it only just enters a tunnel or gateway: it comes out one end or the other. (Tasks 5 and 6)
4. A full-power putt into a tunnel or a sail: the ball never leaves through a lid, wall or seam. (Tasks 5 to 7)
5. Seven holes on a phone at 844x390: every hole, "Stats" and "Change profile" can be reached by finger, keyboard and gamepad. (Task 8)

## The holes

Map units (64 = 1 m), Z up, play along +X. These are starting values: the trials settle the final ones. The routes and pars stay.

**5. Windmill, par 3.** Through the gateway is a straight run at the cup. The side lane is always open, but comes out behind a wall.

```text
 y
  96 +-------------+--------+------------------+
     |             | tower  |                  |
  28 |  tee      sails ==== gateway ==>   cup  |
 -28 |  (z 0)      | tower  |  green (z -24)   |
 -96 +---------+   +--------+---- wall --+     |
     |          ==== side lane =====>          |
-168 +---------+--------------+----------------+
     0            448       576               1088  x
```

**6. Tunnels, par 3.** Three mouths along the far edge of a platform at z 112. They leave the platform's edge and run down its outside in the open, so you can watch the ball through the lids; none passes under a green.

| Mouth | Getting in | Comes out on the lower green (z 0) |
|---|---|---|
| Middle, 72 wide | straight ahead | far corner, behind a wall |
| Left, 48 wide | needs an angle | mid-green, clear shot |
| Right, 48 wide | needs a bank off the side wall | rolls at the cup |

**7. The Works, par 4.** A high first green (z 112), then the Watermill's river, wheel, greens and cup at their existing coordinates.

- Past the sails: gateway, then a tunnel that drops into the *wheel's* lane. The wheel lifts the ball to the upper green.
- Round the side: a tunnel that drops into the *open* lane, then the lower green and the ramp.

---

### Task 1: The windmill

**Files:** Create `src/machines/windmill.rs`, `models/{windmill_tower,windmill_sails}.blend`, `assets/models/{windmill_tower,windmill_sails}.glb`; modify `src/machines/{mod,water_wheel}.rs`, `src/level/{entities,mod}.rs`, `src/ball.rs`, `README.md`

**Interfaces:**
- Consumes `collision_shape`, `drop_collision_shapes`, `Rotor`.
- Produces `Windmill { speed: f32 }` (point class at the sails' axle, `base(Transform, Visibility)`, `speed` in radians per second, default 1.0; at angle 0 the gateway runs along +X); `MachineModels { water_wheel, windmill_tower, windmill_sails }`, all in `all()`; `GameLayer { Default, Ball }` (`PhysicsLayer`, in `src/ball.rs`; balls are members of both).

- [ ] **Step 1:** Failing tests in `windmill.rs`: `sails_turn_at_their_speed` (within 5% after 5 s, at angles 0 and 90; the axle moved under 1 cm); `a_ball_slows_the_sails` (a ball fixed in their path: they drop below 0.1 rad/s and are back within 5% of their speed 3 s after it's removed); `sails_push_a_ball` (a still ball in the sweep is moving at over 0.3 m/s after one is hit); `sails_ignore_the_level` (a static block across their path: speed unchanged); `a_windmill_goes_away_with_its_level` (no sails, tower or joint left, 10 more updates don't panic). In `machines/mod.rs`: `windmill_models_have_their_shapes` (sails: 4 `col_*` hulls, 3.8 m ± 0.1 across; a 0.5 m ball fits through the tower's gateway and not through its walls).
- [ ] **Step 2:** `cargo test --lib machines`. Expected: FAIL.
- [ ] **Step 3:** Model both in a separate background Blender, not the owner's open one. Axle 2.0 m above the green; four sails reaching 1.9 m, 0.35 m wide; tower 2.0 m deep with a gateway 0.875 m wide and 1.0 m high; its floor belongs to the level, not the model.
- [ ] **Step 4:** Implement like `hang_wheels`: a static axle carrying the tower, a dynamic child with `Rotor` and the sails' shape (density 0.35, friction 0.1, `CollisionLayers` that only accept `GameLayer::Ball`), and a `RevoluteJoint` with an `AngularMotor` (`AccelerationBased { stiffness: 0.0, damping: 20.0 }`, `target_velocity` from `speed`, `max_torque` 0.2). They start at full speed. Because they're a `Rotor`, `hold_balls` covers them unchanged.
- [ ] **Step 5:** Run again. Expected: PASS. README: the entity and its models. Commit `feat: windmills whose sails push the ball`.

### Task 2: A ball that's pushed while you aim

**Files:** Modify `src/minigames/putt/{mod,aim}.rs`; test `src/minigames/putt/tests.rs`

**Interfaces:** Consumes `PuttPhase`, `Resting`, `Aim`. Produces nothing new.

- [ ] **Step 1:** Failing tests: `a_pushed_ball_rolls_again` (in `Aiming`, half-way through a drag, the current ball moves at 1 m/s: the phase is `Rolling`, `Aim` is empty, strokes unchanged; once at rest it's `Aiming` again from the new spot); `a_pushed_ball_can_still_sink` (it drops into the cup: the hole ends with the strokes so far); `a_pushed_ball_off_the_course_is_free` (back to where it lay, no stroke added); `trembling_does_not_drop_the_aim` (0.04 m/s: still `Aiming`).
- [ ] **Step 2:** `cargo test --lib putt`. Expected: FAIL.
- [ ] **Step 3:** While `Aiming`, watch the current player's ball; above the "still" speed, clear the aim and go to `Rolling`. Remember that this roll wasn't a stroke, for the off-course case.
- [ ] **Step 4:** Run again. Expected: PASS. Commit `fix(putt): wait for a ball that's pushed while you aim`.

### Task 3: Glass

**Files:** Create `src/machines/glass.rs`, `assets/textures/glass.png` (from `examples/gen_textures.rs`); modify `src/machines/{mod,river}.rs`, `src/level/{entities,mod}.rs`, `README.md`

**Interfaces:** Produces `Glass` (solid class, `base(Visibility)`, convex colliders, static); `see_through(material: &StandardMaterial, alpha: f32) -> StandardMaterial`, now also used by `dress_rivers` and Task 4.

- [ ] **Step 1:** Failing tests: `glass_is_solid_and_see_through` (a small test map: the brush has a static collider, and its material blends with alpha 0.25); `glass_leaves_other_blocks_alone` (a wall using the same texture outside a `Glass` stays opaque).
- [ ] **Step 2:** `cargo test --lib glass`. Expected: FAIL. Implement. Run again. Expected: PASS.
- [ ] **Step 3:** Commit `feat: glass blocks for tunnel lids`.

### Task 4: Fade what hides the ball

**Files:** Create `src/machines/fade.rs`; modify `src/machines/{mod,windmill,water_wheel}.rs`, `docs/backlog.md`

**Interfaces:** Consumes `see_through`, `PlayerCamera`. Produces `Fades` (Component, on a machine's collider entity: tower, sails and wheel).

- [ ] **Step 1:** Failing tests: `the_tower_fades_in_front_of_the_ball` (tower between camera and ball: within 0.5 s its materials reach alpha 0.25; ball beside it: back to opaque within 0.5 s); `only_the_one_in_the_way_fades` (two windmills, one in the way: the other's materials don't change); `walls_do_not_fade`.
- [ ] **Step 2:** `cargo test --lib fade`. Expected: FAIL.
- [ ] **Step 3:** Each frame, cast a ray (Avian's `SpatialQuery`) from each camera to its player's ball, and ease every `Fades` it passes through. Each machine gets its own copies of its materials. When fully back, restore `AlphaMode::Opaque`, so a machine that isn't in the way costs nothing extra.
- [ ] **Step 4:** Run again. Expected: PASS. This also settles the backlog's "buckets hide the ball". Commit `feat: machines fade when they hide the ball`.

### Task 5: Hole 5, Windmill

**Files:** Create `tools/levels/putt/05_windmill.nu`, `assets/levels/putt/05_windmill.map`; modify `src/machines/trials.rs`, `src/level/validate.rs`, `assets/levels/putt/set.ron`, `nurfile`

**Interfaces:** Consumes Tasks 1 to 4. Produces the test harness `Course::new(file: &str)` in place of `Mill` (same methods; the Watermill's trials and numbers unchanged), with `shot(from: Vec3, target: Vec2, speed: f32, wait: f32) -> Resting` that runs until rest, jam, sunk or off; the entry `(file: "05_windmill.map", title: "Windmill", rules: Putt(par: 3))`.

- [ ] **Step 1:** Generalize the harness. `cargo test --lib trials`. Expected: the Watermill's tests PASS as before.
- [ ] **Step 2:** Failing tests: `the_gateway_needs_timing` (12 straight shots at even moments of a quarter turn: at least 4 get through and at least 2 don't); `the_side_lane_is_always_open` (12 shots: all reach the second green in two putts); `nothing_stays_in_the_gateway` (12 soft shots that only just enter: none rests between x 448 and 576 unless `jammed()`); `both_windmill_routes_reach_the_cup` (within 10 strokes; the gateway is shorter). Plus `every_shot_at_the_windmill`, `#[ignore]`d: 180 shots over aims, 6 powers and 6 moments.
- [ ] **Step 3:** Run. Expected: FAIL (no map). Write the hole as drawn, with the gateway's floor falling 1 in 5.
- [ ] **Step 4:** `nur trials`, and tune until 40% to 75% of the 180 get through, none leaves the course, and every ball that ends against stopped sails is `jammed()`. Order: `speed`, then `max_torque`, then the gateway's width. One change at a time.
- [ ] **Step 5:** `validate.rs`: a `windmill`'s `speed` is above 0.3, so `hold_balls` can tell turning sails from stopped ones. Full suite PASS. Commit `feat(putt): the Windmill hole`.

### Task 6: Hole 6, Tunnels

**Files:** Create `tools/tunnel.nu`, `tools/levels/putt/06_tunnels.nu`, `assets/levels/putt/06_tunnels.map`; modify `src/machines/trials.rs`, `assets/levels/putt/set.ron`

**Interfaces:** Consumes `Glass`, `Course`. Produces `tunnel [mouth: list, heading: string, legs: list] -> record<blocks: list, glass: list, exit: list>`: `heading` is one of `+x -x +y -y`; each leg is a length in units, or `left`/`right` for a corner. It lays floor, side walls and lids 48 wide inside, falls 1 in 6 on legs and 1 in 5 on corners, and stops with an error for a leg shorter than 48. The entry `(file: "06_tunnels.map", title: "Tunnels", rules: Putt(par: 3))`.

- [ ] **Step 1:** Failing tests: `each_mouth_has_its_own_exit` (12 shots into each at 1 to 7 m/s: every one that enters comes out at that mouth's exit); `nothing_stops_in_a_tunnel` (12 shots at the slowest speed that enters: none rests inside); `the_easy_mouth_is_the_long_way` (scripted putts from each exit: right takes fewer strokes than left, and left fewer than middle). Plus `every_shot_into_the_tunnels`, `#[ignore]`d: 60 shots per mouth.
- [ ] **Step 2:** Run. Expected: FAIL. Write `tunnel.nu` (corners get a 45 degree wall across the outside, leaving 40 units clear), then the hole. The platform's walls have openings only at the mouths.
- [ ] **Step 3:** `nur trials`. Expected: 180 of 180 out of the right exit, none stopped inside, none off the course.
- [ ] **Step 4:** Full suite PASS. Commit `feat(putt): the Tunnels hole`.

### Task 7: Hole 7, The Works

**Files:** Create `tools/watermill.nu`, `tools/levels/putt/07_works.nu`, `assets/levels/putt/07_works.map`; modify `tools/levels/putt/04_watermill.nu`, `src/machines/trials.rs`, `assets/levels/putt/set.ron`

**Interfaces:** Consumes everything above. Produces `watermill []` (everything of hole 4 beyond its first green: blocks, rivers, wheel, cup), used by holes 4 and 7; the entry `(file: "07_works.map", title: "The Works", rules: Putt(par: 4))`.

- [ ] **Step 1:** Move the shared part into `tools/watermill.nu` and run `nur levels`. Expected: `git diff --stat assets/levels` is empty.
- [ ] **Step 2:** Failing tests: `past_the_sails_leads_to_the_wheel` (every shot through the gateway is lifted to the upper green); `round_the_side_leads_past_the_wheel` (12 shots: all reach the lower green); `both_works_routes_reach_the_cup` (within 10 strokes; the gateway is shorter). Plus `every_shot_at_the_works`, `#[ignore]`d: 180 shots.
- [ ] **Step 3:** Run. Expected: FAIL. Write the hole. Each tunnel ends above the water with a drop, pointing down its lane.
- [ ] **Step 4:** `nur trials`, and tune the drops until all gateway shots are lifted, all side shots go downstream, and none is stuck without being `jammed()`. The wheel's own numbers stay as they are.
- [ ] **Step 5:** Full suite PASS, everyday trials for all four machine holes under 30 s together. Commit `feat(putt): The Works, with every machine`.

### Task 8: Menu, phone pass and docs

**Files:** Modify `src/menu/level_select.rs`, `README.md`, `docs/backlog.md`, the design

**Interfaces:** Consumes `scroll_column`.

- [ ] **Step 1:** Failing tests: `the_level_select_scrolls` (the levels sit in one `ScrollArea`; the title, "Stats" and "Change profile" are outside it); `the_course_has_seven_holes` (button text: 7 holes, par 21).
- [ ] **Step 2:** `cargo test --lib menu`. Expected: FAIL. Implement with `scroll_column`. Run again. Expected: PASS.
- [ ] **Step 3:** Play the web build at 844x390 with touch, in a headless browser: each hole by each route, the fades, glass lids over a rolling ball, level select by finger and arrow keys, and the seven-hole scorecard with four players. Expected: at least 50 fps on The Works.
- [ ] **Step 4:** README (holes, entities, `nur trials`), backlog, and the design: part 2 done, and these findings beside the wheel's. Commit `feat(putt): scrolling level select, and docs for the new holes`.
