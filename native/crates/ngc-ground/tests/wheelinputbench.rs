//! tools/wheelinputbench.mjs ported whole: the racing-wheel reader on fake pads (detection by id, the pedals found
//! from their rest values, a hat axis ignored, the user's override, paddles as edges).

use ngc_ground::wheeled::wheelinput::{Axis, AxisMap, Pad, WheelInput, parse_axes, wheel_id};

fn pad(uid: u64, id: &str, axes: &[f64]) -> Pad {
    Pad { uid, id: id.into(), connected: true, axes: axes.to_vec(), buttons: vec![false; 16] }
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn wheelinputbench() {
    let (mut pass, mut fail) = (0, Vec::new());
    let mut ok = |c: bool, name: &str, info: String| {
        println!("{}  {:<56} {info}", if c { "PASS" } else { "FAIL" }, name);
        if c { pass += 1 } else { fail.push(name.to_string()) }
    };
    ok(
        wheel_id("G29 Driving Force Racing Wheel (Vendor: 046d Product: c24f)"),
        "Logitech G29 is a wheel",
        String::new(),
    );
    ok(
        wheel_id("Logitech G920 Driving Force Racing Wheel for Xbox One (Vendor: 046d Product: c262)"),
        "Logitech G920 is a wheel",
        String::new(),
    );
    ok(
        wheel_id("Thrustmaster T150 Racing Wheel (Vendor: 044f Product: b677)"),
        "Thrustmaster T150 is a wheel",
        String::new(),
    );
    ok(
        !wheel_id("T.Flight Hotas 4 (Vendor: 044f Product: b67c)")
            && !wheel_id("T-Rudder (Vendor: 044f Product: b679)"),
        "the HOTAS and the T-Rudder are not",
        String::new(),
    );
    ok(!wheel_id("Xbox 360 Controller (XInput STANDARD GAMEPAD)"), "an Xbox pad is not", String::new());
    {
        let mut w = WheelInput::new(None);
        let mut p = pad(1, "G29 Driving Force Racing Wheel", &[0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.2857]);
        let r = w.read(&[None, Some(p.clone())]);
        ok(
            r.as_ref().is_some_and(|r| r.gas == 0.0 && r.brake == 0.0 && r.clutch == 0.0 && r.steer == 0.0),
            "at rest: no pedals, centred",
            format!("{:?}", r.map(|r| [r.gas, r.brake, r.clutch])),
        );
        let m = w.map.unwrap();
        ok(
            m.gas.unwrap().i == 1.0 && m.brake.unwrap().i == 2.0 && m.clutch.unwrap().i == 3.0,
            "pedals found on axes 1, 2, 3 (hat on 9 ignored)",
            format!("{m:?}"),
        );
        p.axes[0] = -0.5;
        p.axes[1] = -1.0;
        p.axes[2] = 0.0;
        let r = w.read(&[Some(p.clone())]).unwrap();
        ok(
            near(r.steer, -0.5) && near(r.gas, 1.0) && near(r.brake, 0.5),
            "half left, gas floored, brake half",
            format!("{} {} {}", r.steer, r.gas, r.brake),
        );
        p.buttons[4] = true;
        let up1 = w.read(&[Some(p.clone())]).unwrap().up;
        let r = w.read(&[Some(p.clone())]).unwrap();
        ok(up1 && !r.up, "right paddle: one shift-up edge", String::new());
    }
    {
        let mut w = WheelInput::new(None);
        let mut p = pad(2, "Logitech G923 Racing Wheel", &[0.02, -1.0, -1.0, -1.0]);
        w.read(&[Some(p.clone())]);
        p.axes[1] = 1.0;
        let r = w.read(&[Some(p.clone())]).unwrap();
        ok(
            near(r.gas, 1.0) && r.brake == 0.0,
            "pedals released at -1 (reversed driver): floored gas reads 1",
            format!("{}", r.gas),
        );
        let mut w2 = WheelInput::new(None);
        let q = pad(3, "Thrustmaster T300RS Racing wheel", &[0.0, 0.0, 0.0, 0.0]);
        let r = w2.read(&[Some(q)]).unwrap();
        ok(r.gas == 0.0 && r.brake == 0.0, "pedals first seen at 0: released (until touched)", String::new());
    }
    {
        let want = AxisMap {
            steer: Some(Axis { i: 0.0, inv: false }),
            gas: Some(Axis { i: 5.0, inv: true }),
            brake: Some(Axis { i: 2.0, inv: false }),
            clutch: None,
        };
        ok(parse_axes(Some("0,!5,2")) == Some(want), "parseAxes(\"0,!5,2\")", String::new());
        let mut w = WheelInput::new(Some(Box::new(|_| Ok(Some("0,5,2".to_string())))));
        let mut p = pad(4, "Fanatec CSL Elite Wheel", &[0.3, 0.0, 1.0, 0.0, 0.0, 1.0]);
        w.read(&[Some(p.clone())]);
        p.axes[5] = -1.0;
        let r = w.read(&[Some(p.clone())]).unwrap();
        ok(
            w.map.unwrap().gas.unwrap().i == 5.0 && near(r.gas, 1.0) && near(r.steer, 0.3),
            "override: gas on axis 5",
            format!("{}", r.gas),
        );
    }
    ok(
        WheelInput::new(None)
            .read(&[Some(pad(5, "Xbox 360 Controller (XInput STANDARD GAMEPAD)", &[0.0, 0.0, 0.0, 0.0]))])
            .is_none(),
        "no wheel: null (the gamepad path drives)",
        String::new(),
    );
    println!("\n{pass} passed, {} failed", fail.len());
    assert!(fail.is_empty(), "{fail:?}");
}
