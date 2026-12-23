//! The people playing together on this device: who they are, whose turn it is, and which
//! controller each one uses.
//!
//! This knows nothing about any one mini-game, so every mini-game with turns can use it.
use bevy::prelude::*;

/// The most people in a party.
pub const MAX_PLAYERS: usize = 4;

/// Each player's colour, by their place in the party: sRGB red, green and blue. None is close to
/// the green of grass.
pub const COLOURS: [[u8; 3]; MAX_PLAYERS] = [
    [235, 80, 60],
    [60, 120, 235],
    [245, 200, 40],
    [160, 80, 210],
];

/// A player's colour (see [`COLOURS`]).
pub fn colour(player: usize) -> Color {
    let [r, g, b] = COLOURS[player % MAX_PLAYERS];
    Color::srgb_u8(r, g, b)
}

/// How a mini-game with turns decides who's next.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TurnOrder {
    /// A player finishes the hole (or whatever they're doing), then the next one starts.
    #[default]
    OneAtATime,
    /// One stroke each, with everyone in play at once, so they can knock each other about.
    Bumping,
}

/// The turn order to suggest with this many gamepads connected. Bumping changes players after
/// nearly every stroke, which is tiresome when that means passing one phone or keyboard round.
pub fn default_order(gamepads: usize) -> TurnOrder {
    if gamepads >= 2 {
        TurnOrder::Bumping
    } else {
        TurnOrder::OneAtATime
    }
}

/// What a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// Whatever is connected: for playing alone, and for someone whose gamepad went missing.
    Any,
    /// The keyboard, mouse or touch screen.
    KeyboardPointer,
    /// One specific gamepad.
    Gamepad(Entity),
}

/// One person in the party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Their profile's name.
    pub profile: String,
    pub device: Device,
}

/// Everyone playing, in turn order.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub members: Vec<Member>,
    /// Whose turn it is (an index into `members`).
    pub current: usize,
    pub order: TurnOrder,
}

impl Party {
    /// One person, using any device.
    pub fn solo(profile: String) -> Self {
        Self {
            members: vec![Member {
                profile,
                device: Device::Any,
            }],
            current: 0,
            order: TurnOrder::OneAtATime,
        }
    }
}

/// The device that counts right now: a gamepad that's no longer connected becomes
/// [`Device::Any`], so its owner can carry on with whatever is there.
pub fn usable(device: Device, gamepads: &[Entity]) -> Device {
    match device {
        Device::Gamepad(pad) if !gamepads.contains(&pad) => Device::Any,
        device => device,
    }
}

/// Whether a device may have to change hands before `next` plays: they share theirs with anyone,
/// and didn't just play themselves. `previous` is whoever played last (`None` on a hole's first
/// turn). It needn't be them who holds the device: someone with their own may have played in
/// between.
pub fn must_pass(party: &Party, previous: Option<usize>, next: usize, gamepads: &[Entity]) -> bool {
    let device = |member: usize| usable(party.members[member].device, gamepads);
    let shared = |other: usize| {
        let (a, b) = (device(next), device(other));
        a == b || a == Device::Any || b == Device::Any
    };
    previous != Some(next) && (0..party.members.len()).any(|other| other != next && shared(other))
}

/// The device something was just pressed on, if any.
pub fn pressed_device(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    touches: &Touches,
    gamepads: &Query<(Entity, &Gamepad)>,
) -> Option<Device> {
    if let Some((pad, _)) = gamepads
        .iter()
        .find(|(_, pad)| pad.get_just_pressed().next().is_some())
    {
        return Some(Device::Gamepad(pad));
    }
    let pressed = keys.get_just_pressed().next().is_some()
        || mouse.get_just_pressed().next().is_some()
        || touches.any_just_pressed();
    pressed.then_some(Device::KeyboardPointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: Device = Device::KeyboardPointer;

    fn party(devices: &[Device]) -> Party {
        Party {
            members: devices
                .iter()
                .map(|&device| Member {
                    profile: "Sam".into(),
                    device,
                })
                .collect(),
            current: 0,
            order: TurnOrder::OneAtATime,
        }
    }

    fn pads() -> [Entity; 2] {
        let mut world = World::new();
        [world.spawn_empty().id(), world.spawn_empty().id()]
    }

    #[test]
    fn a_missing_gamepad_falls_back_to_any() {
        let [a, b] = pads();
        assert_eq!(usable(Device::Gamepad(a), &[a, b]), Device::Gamepad(a));
        assert_eq!(usable(Device::Gamepad(a), &[b]), Device::Any);
        assert_eq!(usable(KEYS, &[]), KEYS);
    }

    #[test]
    fn two_gamepads_make_it_bumping() {
        use TurnOrder::*;
        let orders = [0, 1, 2, 3].map(default_order);
        assert_eq!(orders, [OneAtATime, OneAtATime, Bumping, Bumping]);
    }

    #[test]
    fn sharing_means_passing() {
        let [a, b] = pads();
        let shared = party(&[KEYS, KEYS]);
        assert!(must_pass(&shared, Some(0), 1, &[]));
        assert!(!must_pass(&shared, Some(1), 1, &[]), "they already have it");
        let own = party(&[Device::Gamepad(a), Device::Gamepad(b)]);
        assert!(!must_pass(&own, Some(0), 1, &[a, b]));
        assert!(must_pass(&own, Some(0), 1, &[a]), "their gamepad is gone");
        assert!(!must_pass(&Party::solo("Sam".into()), None, 0, &[]));
        // Someone with their own gamepad played in between: the keyboard still changes hands.
        let mixed = party(&[KEYS, Device::Gamepad(a), KEYS]);
        assert!(must_pass(&mixed, Some(1), 2, &[a]));
        assert!(!must_pass(&mixed, Some(0), 1, &[a]));
    }

    #[test]
    fn the_first_turn_passes_only_a_shared_device() {
        let [a, _] = pads();
        assert!(must_pass(&party(&[KEYS, KEYS]), None, 0, &[]));
        let mixed = party(&[Device::Gamepad(a), KEYS, KEYS]);
        assert!(!must_pass(&mixed, None, 0, &[a]));
        assert!(must_pass(&mixed, None, 1, &[a]));
    }
}
