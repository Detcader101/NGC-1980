//! The unchanged tools/footbench.mjs stub world, using the actual native platform and walker.
use ngc_core::{jsmath as m, three::Vector3};
use ngc_infantry::{
    footplatform::{self, PlatformWorld, ShipFrame},
    footsim::WalkerWorld,
};
use serde_json::{Value, json};
pub struct World {
    pub ship: ShipFrame,
}
impl Default for World {
    fn default() -> Self {
        Self { ship: ShipFrame { position: Vector3::new(200., 0., 0.), ..Default::default() } }
    }
}
pub fn terrain(x: f64, z: f64) -> f64 {
    let slope = m::tan(40. * std::f64::consts::PI / 180.);
    if x > 100. {
        -6.
    } else if x > 90. {
        -(x - 90.) * 0.6
    } else if x > 20. && x < 22. {
        0.4
    } else if x > 30. && x < 31. && z.abs() < 5. {
        3.
    } else if x > 40. && x < 50. && z.abs() < 5. {
        (x - 40.) * slope
    } else if (50. ..60.).contains(&x) && z.abs() < 5. {
        10. * slope
    } else {
        0.
    }
}
impl World {
    pub fn deck(&self, x: f64, z: f64) -> f64 {
        let [lx, lz] = self.ship.to_local(x, z);
        if lx.abs() < 10. && lz.abs() < 30. { self.ship.position.y + 8. } else { -1e9 }
    }
}
impl PlatformWorld for World {
    fn deck_y(&mut self, x: f64, z: f64, _: f64) -> f64 {
        self.deck(x, z)
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<Value> {
        (self.deck(x, z) > -1e8).then(|| json!({"$ship":1}))
    }
    fn frame(&self, u: &Value) -> ShipFrame {
        assert_eq!(u, &json!({"$ship":1}));
        self.ship
    }
}
impl WalkerWorld for World {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64, tall: Option<f64>) -> f64 {
        let t = terrain(x, z);
        let d = self.deck(x, z);
        if d > -1e8 {
            if d <= y + step {
                return m::max(d, t);
            }
            if y + tall.unwrap_or(1.8) < self.ship.position.y - 4. {
                return t;
            }
            return f64::INFINITY;
        }
        t
    }
    fn sample(&mut self, x: f64, z: f64, o: &mut Value) {
        let d = self.deck(x, z);
        let t = terrain(x, z);
        if d > -1e8 {
            o["h"] = json!(d);
            o["surface"] = json!("deck");
            o["water"] = json!(0);
            o["ny"] = json!(1);
            return;
        }
        o["h"] = json!(t);
        o["water"] = json!(if t < 0. { -t } else { 0. });
        o["surface"] = json!(if t <= 0. && x > 90. {
            "water"
        } else if (z - 20.).abs() < 2. {
            "road"
        } else {
            "grass"
        });
        let e = 0.5;
        let hx = terrain(x + e, z) - terrain(x - e, z);
        let hz = terrain(x, z + e) - terrain(x, z - e);
        o["ny"] = json!(2. * e / m::hypot3(hx, 2. * e, hz));
    }
    fn collide(&mut self, _: &mut Value) -> f64 {
        0.
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        let [bx, bz] = self.ship.to_world(0., 30.3);
        let fx = -m::sin(self.ship.yaw);
        let fz = -m::cos(self.ship.yaw);
        let dx = x - bx;
        let dz = z - bz;
        let along = dx * fz - dz * fx;
        let off = -(dx * fx + dz * fz);
        if along.abs() < 0.6
            && off > -0.2
            && off < r + 0.45
            && y > self.ship.position.y - 2.2
            && y < self.ship.position.y + 8. + 0.2
        {
            let [tx, tz] = self.ship.to_world(0., 30. - 0.9);
            Some(
                json!({"x":bx,"z":bz,"fx":fx,"fz":fz,"y0":self.ship.position.y-1.6,"y1":self.ship.position.y+8.,"tx":tx,"tz":tz,"name":"STERN","ship":{"$ship":1}}),
            )
        } else {
            None
        }
    }
    fn carry(&mut self, o: &mut Value) {
        footplatform::carry(o, self);
    }
    fn settle(&mut self, o: &mut Value, on: bool) {
        footplatform::settle(o, on, self);
    }
    fn surface_speed(&self, s: &str) -> Option<f64> {
        Some(match s {
            "road" | "deck" | "dirt" => 1.,
            "grass" => 0.95,
            "rock" => 0.85,
            "sand" => 0.8,
            "mud" => 0.7,
            "water" => 0.5,
            "hole" => 0.,
            _ => return None,
        })
    }
}
