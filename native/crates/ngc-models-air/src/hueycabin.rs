//! `game/js/hueycabin.js`: the UH-1H cabin's troop seating, one table shared by the model (the seats), the player's
//! ride seats and the AI troop lift. Source: TM 55-1520-210-23-1 (1987) para 2-253/2-254 and figure 2-49 (public
//! domain). Model frame: x right, y up, -z forward, metres; cabin floor y -1.05.

use std::f64::consts::PI;

/// `FS(z)`: fuselage station (inches) of a model z.
pub fn fs(z: f64) -> f64 {
    z / 0.0254 + 137.7
}

/// `zFS(fs)`: the model z of a fuselage station.
pub fn z_fs(fs: f64) -> f64 {
    (fs - 137.7) * 0.0254
}

/// `CABIN`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cabin {
    pub floor: f64,
    pub seat_y: f64,
    /// forward cant bulkhead FS 127.5: the transmission support's face, the five-man bench's back
    pub rear: f64,
    /// aft cabin bulkhead FS 166
    pub aft: f64,
    /// the wells either side of the transmission support
    pub well: [f64; 2],
    pub well_x: f64,
    /// M60D pintle (left; mirrored right)
    pub gun: [f64; 3],
    /// gunner (left) / crew chief (right): x, z on the aft place of each well seat
    pub crew: [f64; 2],
}

pub const CABIN: Cabin = Cabin {
    floor: -1.05,
    seat_y: -0.6,
    rear: -0.26,
    aft: 0.72,
    well: [-0.26, 0.72],
    well_x: 0.62,
    gun: [-1.1, -0.18, 0.56],
    crew: [-0.8, 0.36],
};

/// A seat's kind: bench (facing forward), well (facing outboard), fold (facing aft), door (on the floor in the doorway).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatKind {
    Bench,
    Well,
    Fold,
    Door,
}

/// One entry of `TROOP_SEATS` / `DOOR_PLACES`: hips = the seat point (x, z), yaw 0 = facing forward, +PI/2 = left.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub id: String,
    pub label: String,
    pub kind: SeatKind,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
}

fn seat(id: &str, label: &str, kind: SeatKind, x: f64, z: f64, yaw: f64) -> Seat {
    Seat { id: id.to_string(), label: label.to_string(), kind, x, z, yaw }
}

/// `TROOP_SEATS`, in the JS order.
pub fn troop_seats() -> Vec<Seat> {
    let mut v: Vec<Seat> = [-0.84, -0.42, 0.0, 0.42, 0.84]
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            seat(
                &format!("bench{i}"),
                &format!("TROOP SEAT {} (AFT BENCH)", i + 1),
                SeatKind::Bench,
                x,
                CABIN.rear - 0.22,
                0.0,
            )
        })
        .collect();
    v.push(seat("wellL", "LEFT WELL SEAT", SeatKind::Well, -0.8, -0.06, PI / 2.0));
    v.push(seat("wellR", "RIGHT WELL SEAT", SeatKind::Well, 0.8, -0.06, -PI / 2.0));
    v.push(seat("foldL", "LEFT FOLDING SEAT (BEHIND THE CREW)", SeatKind::Fold, -0.55, -1.36, PI));
    v.push(seat("foldR", "RIGHT FOLDING SEAT (BEHIND THE CREW)", SeatKind::Fold, 0.55, -1.36, PI));
    v
}

/// `DOOR_PLACES`: on the floor, legs over the sill.
pub fn door_places() -> Vec<Seat> {
    vec![
        seat("doorL", "LEFT DOOR", SeatKind::Door, -0.98, -1.0, PI / 2.0),
        seat("doorR", "RIGHT DOOR", SeatKind::Door, 0.98, -1.0, -PI / 2.0),
    ]
}

/// `ENTRY_Z`: where troops climb in and out (the doorway's aft part).
pub const ENTRY_Z: f64 = 0.43;
/// `TROOP_CAPACITY` (`TROOP_SEATS.length`).
pub const TROOP_CAPACITY: usize = 9;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats() {
        assert_eq!(troop_seats().len(), TROOP_CAPACITY);
        assert_eq!(troop_seats()[0].z, -0.26 - 0.22);
        assert!((fs(z_fs(166.0)) - 166.0).abs() < 1e-12);
    }
}
