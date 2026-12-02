//! The SR-71A's two cockpits measured from open photographs (native, no JS source): the tables [`crate::sr71pit`]
//! builds from. Nothing here comes from the SR-71A-1 flight manual, `tools/blueprint/sr71/panel-pilot.json`,
//! `consoles.json` or `game/img/sr71/` (the manual carries an export-control warning and a limited distribution
//! statement: docs/ngc1980/reference/sr71/SOURCES.md).
//!
//! **The pilot's instrument panel** is measured on photograph p11 (SOURCES.md: the National Museum of the USAF's
//! "forward cockpit, instrument panel detail", public domain, 61-7976, square-on, 1920 x 1080): each item's centre and
//! case size in the photograph's pixels. The scale is [`PX_PER_M`]: three kinds of standard instrument case agree on
//! it (the 3 ATI cases of the altimeter and the IVSI, 3.25 in, measure 180 and 175 px; the 2 ATI engine dials, 2.0 in,
//! 105-110 px; the 5 in attitude director, 270 px: 55 px an inch). The origin is the attitude director's centre,
//! [`ORIGIN`]. Centres were read from the full picture and from 1.6x crops: about +-8 px (+-4 mm).
//!
//! **The consoles and the RSO's cockpit** are seen only at an angle (p9, p10, p12, p13): their places are estimates
//! (+-2 cm), in metres, and every legend that could not be read is marked so. The RSO's sensor panels are removed on
//! every museum airframe photographed: those rows are blank plates, reported as not sourced.

/// Photograph p11's pixels a metre at the panel (55 px an inch).
pub const PX_PER_M: f64 = 2165.0;
/// The attitude director's centre on p11 (px): the panel frame's origin.
pub const ORIGIN: [f64; 2] = [940.0, 385.0];
/// Where the panel folds back into its wings (p11 x, px): the left wing outboard of the TEMP dial's panel seam, the
/// right one outboard of the engine dials (p10 shows both seams).
pub const SEAM_L: f64 = 330.0;
pub const SEAM_R: f64 = 1515.0;
/// The wings' fold toward the pilot (rad), estimated from p10.
pub const FOLD: f64 = 0.5;
/// The panel's top edge on p11 (px), left to right; its foot is [`BOTTOM`]. The left end runs past the picture to
/// take the cabin altimeter, whose left edge the photograph cuts.
pub const TOP: [[f64; 2]; 16] = [
    [-40.0, 660.0],
    [0.0, 640.0],
    [300.0, 470.0],
    [440.0, 395.0],
    [600.0, 330.0],
    [615.0, 215.0],
    [705.0, 200.0],
    [710.0, 60.0],
    [835.0, 0.0],
    [1055.0, 0.0],
    [1060.0, 120.0],
    [1245.0, 120.0],
    [1250.0, 345.0],
    [1290.0, 400.0],
    [1520.0, 425.0],
    [1920.0, 560.0],
];
/// The panel's foot on p11 (px): below the picture's edge (the trim dials' cases end at 1088).
pub const BOTTOM: f64 = 1100.0;

/// What a pilot's panel item is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A dial whose face the port draws in its atlas (`sr71draw.rs`, live at 12 Hz): the key of its atlas cell.
    Atlas(&'static str),
    /// A dial whose face this crate draws ([`Face`]) with needles that are geometry.
    Own(Face),
    /// A caption or indicator lamp: its colour when lit.
    Lamp(u32),
    /// A column of `n` sequence lamps.
    LampColumn(u32, usize),
    /// A toggle switch: body and lever.
    Toggle,
    /// A toggle under a hinged guard.
    Guarded,
    /// A rotary selector: knob and pointer.
    Rotary,
    /// A plain knob.
    Knob,
    /// A push button (square cap).
    Button,
    /// The drag chute T-handle.
    ChuteHandle,
    /// The landing gear handle.
    GearHandle,
    /// No geometry: a group title, only its placard.
    Title,
}

/// The faces this crate draws (`crate::sr71pit`), each with its scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// FUEL POUNDS x1000, 0-80, with a totaliser drum.
    Fuel,
    /// LIQ N, 0-50.
    LiqN,
    /// LIQ N LITERS, 0-100.
    LiqNLitres,
    /// CG % MAC, 14-30, red band at the aft limit.
    Cg,
    /// FUEL TANK (pressure, psi), -2 to +8.
    FuelTank,
    /// TEMP deg F, 40-160 (the TEMP IND SELECTOR's reading).
    TempF,
    /// SPIKE INCHES AFT, two needles (L, R).
    Spike,
    /// FWD BYPASS DOOR % OPEN, two needles (L, R).
    Bypass,
    /// ROLL TRIM, L-R.
    RollTrim,
    /// CABIN ALT, x1000 ft.
    Cabin,
    /// LIQUID OXYGEN, litres.
    Lox,
}

/// One item of the pilot's panel as photograph p11 shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    /// the legend as read on the photograph (what it reads or switches)
    pub legend: &'static str,
    /// the short placard drawn above it ("" for none: the dial's own face says it)
    pub plac: &'static str,
    pub kind: Kind,
    /// centre on p11 (px)
    pub x: f64,
    pub y: f64,
    /// case width; `h` 0 for a round case
    pub w: f64,
    pub h: f64,
    /// a square case behind the round face (3 ATI and larger)
    pub sq: bool,
}

const fn it(
    id: &'static str,
    legend: &'static str,
    plac: &'static str,
    kind: Kind,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    sq: bool,
) -> Item {
    Item { id, legend, plac, kind, x, y, w, h, sq }
}

use Kind::*;

/// The pilot's instrument panel (p11), its wings included.
pub const PANEL: &[Item] = &[
    // ---- the tower and its top row
    it("sby", "standby attitude (CLI-MB / DI-VE)", "", Atlas("sby"), 942.0, 92.0, 200.0, 0.0, true),
    it("aoa", "ANGLE OF ATTACK", "", Atlas("aoa"), 760.0, 142.0, 96.0, 125.0, true),
    it("lampMC", "CAUTION (master caution: legend partly read)", "", Lamp(0xffb030), 1110.0, 145.0, 75.0, 28.0, false),
    it("swAirRefuel", "AIR REFUEL / OFF", "AIR REFUEL", Toggle, 683.0, 232.0, 0.0, 0.0, false),
    it("lampNWS", "NWS", "NWS", Lamp(0x40e060), 652.0, 305.0, 30.0, 30.0, false),
    it("lampKEAS", "KEAS", "", Lamp(0xffb030), 700.0, 300.0, 40.0, 34.0, false),
    it("lampRefuel", "AIR RFL PUSH TO RESET: READY / DISC", "AIR RFL", Lamp(0x40e060), 750.0, 300.0, 40.0, 40.0, false),
    it("clock", "clock", "", Atlas("clock"), 1160.0, 272.0, 130.0, 0.0, true),
    // ---- the flight instruments
    it("asi", "MACH / KNOTS IAS", "", Atlas("asi"), 690.0, 432.0, 180.0, 0.0, true),
    it("cit", "COMP INLET TEMP deg C", "", Atlas("cit"), 515.0, 457.0, 120.0, 0.0, true),
    it("adi", "attitude director (CLIMB / DIVE)", "", Atlas("adi"), 940.0, 385.0, 270.0, 300.0, true),
    it("alt", "ALT", "", Atlas("alt"), 1185.0, 437.0, 180.0, 0.0, true),
    it("rpmL", "RPM x100, left", "", Atlas("rpmL"), 1335.0, 462.0, 108.0, 0.0, false),
    it("rpmR", "RPM x100, right", "", Atlas("rpmR"), 1445.0, 462.0, 108.0, 0.0, false),
    it(
        "chute",
        "DRAG CHUTE: PULL TO DEPLOY, JETTISON - PUSH",
        "PULL TO DEPLOY",
        ChuteHandle,
        380.0,
        515.0,
        160.0,
        34.0,
        false,
    ),
    it("lampRsoEj", "RSO EJECTED", "", Lamp(0xff3020), 510.0, 580.0, 95.0, 42.0, false),
    it("swRsoBailout", "RSO BAILOUT: GO / OFF / ALERT", "RSO BAILOUT", Guarded, 440.0, 681.0, 0.0, 0.0, false),
    it("cip", "CIP PSIA", "", Atlas("cip"), 540.0, 682.0, 115.0, 0.0, true),
    it("tdi", "EAS-KNOTS / ALTITUDE-FT / MACH counters", "", Atlas("tdi"), 700.0, 642.0, 150.0, 178.0, true),
    it("hsi", "horizontal situation (MILES, COURSE)", "", Atlas("hsi"), 940.0, 662.0, 270.0, 215.0, true),
    it("lampMarker", "MARKER BEACON", "MARKER BEACON", Lamp(0x8ab0ff), 1085.0, 545.0, 22.0, 0.0, false),
    it("ivsi", "IVSI VERTICAL SPEED", "", Atlas("ivsi"), 1175.0, 645.0, 180.0, 0.0, true),
    it(
        "lampUnstL",
        "window above the left EGT (legend taped over): L UNSTART here, unverified",
        "L",
        Lamp(0xffb030),
        1300.0,
        555.0,
        70.0,
        55.0,
        false,
    ),
    it(
        "lampUnstR",
        "window above the right EGT (legend taped over): R UNSTART here, unverified",
        "R",
        Lamp(0xffb030),
        1450.0,
        552.0,
        70.0,
        55.0,
        false,
    ),
    it("egtL", "EGT deg C, left", "", Atlas("egtL"), 1330.0, 645.0, 108.0, 0.0, false),
    it("egtR", "EGT deg C, right", "", Atlas("egtR"), 1440.0, 645.0, 108.0, 0.0, false),
    it("swPusher", "PUSHER/SHAKER / OFF / SHAKER ONLY (APW)", "PUSHER/SHAKER", Toggle, 375.0, 784.0, 0.0, 0.0, false),
    it("spike", "SPIKE INCHES AFT (L and R needles)", "", Own(Face::Spike), 465.0, 800.0, 108.0, 0.0, false),
    it("byp", "FWD BYPASS DOOR % OPEN (L and R needles)", "", Own(Face::Bypass), 590.0, 800.0, 108.0, 0.0, false),
    it("acc", "ACCELERATION G UNITS", "", Atlas("acc"), 710.0, 800.0, 108.0, 0.0, false),
    it("knobHdg", "HEADING SET", "HEADING SET", Knob, 838.0, 762.0, 40.0, 0.0, false),
    it("knobCrs", "COURSE SET", "COURSE", Knob, 1035.0, 760.0, 40.0, 0.0, false),
    it(
        "map",
        "screen under the HSI, behind the stick (legend unread): the port's nav map here",
        "",
        Atlas("map"),
        905.0,
        890.0,
        205.0,
        225.0,
        true,
    ),
    it(
        "rotMode",
        "DISPLAY MODE SEL: ANS / INS / TACAN / ADF / ILS / APPROACH",
        "DISPLAY MODE SEL",
        Rotary,
        1120.0,
        795.0,
        60.0,
        0.0,
        false,
    ),
    it("btnTacan", "TACAN", "", Button, 1225.0, 775.0, 34.0, 30.0, false),
    it("lampDerichL", "FUEL DERICH, left", "", Lamp(0xff8020), 1270.0, 712.0, 24.0, 0.0, false),
    it("lampDerichR", "FUEL DERICH, right", "FUEL DERICH", Lamp(0xff8020), 1490.0, 712.0, 24.0, 0.0, false),
    it("nozL", "nozzle PERCENT OPEN x10, left", "", Atlas("nozL"), 1315.0, 772.0, 105.0, 0.0, false),
    it("nozR", "nozzle PERCENT OPEN x10, right", "", Atlas("nozR"), 1430.0, 772.0, 105.0, 0.0, false),
    it("swBrgSel", "BEARING SELECT TAC/ADF / NORMAL", "BEARING SELECT", Toggle, 1108.0, 905.0, 0.0, 0.0, false),
    it("hydLR", "HYD PRESS SPIKE PSI x1000", "", Atlas("hydLR"), 1195.0, 885.0, 105.0, 0.0, false),
    it("ffL", "FUEL FLOW PPH x1000, left", "", Atlas("ffL"), 1315.0, 885.0, 105.0, 0.0, false),
    it("ffR", "FUEL FLOW PPH x1000, right", "", Atlas("ffR"), 1430.0, 885.0, 105.0, 0.0, false),
    it("swAttRef", "ATT REF SELECT ANS", "ATT REF SELECT", Toggle, 1105.0, 1022.0, 0.0, 0.0, false),
    it("hydAB", "HYD PRESS SURF CONT PSI x1000", "", Atlas("hydAB"), 1195.0, 1012.0, 105.0, 0.0, false),
    it("oilL", "OIL PRESS PSI, left", "", Atlas("oilL"), 1315.0, 1012.0, 105.0, 0.0, false),
    it("oilR", "OIL PRESS PSI, right", "", Atlas("oilR"), 1430.0, 1012.0, 105.0, 0.0, false),
    // ---- the inlet row and the trims
    it("rotSpikeL", "SPIKE MACH INCR, left: AUTO, 2.2 - 3.2", "SPIKE", Rotary, 394.0, 937.0, 70.0, 0.0, false),
    it("rotSpikeR", "SPIKE MACH INCR, right", "MACH INCR", Rotary, 530.0, 940.0, 70.0, 0.0, false),
    it("rotBypL", "FWD BY PASS, left: AUTO, CLOSE - OPEN", "FWD BY PASS", Rotary, 630.0, 940.0, 60.0, 0.0, false),
    it("rotBypR", "FWD BY PASS, right", "", Rotary, 745.0, 940.0, 60.0, 0.0, false),
    it("swRestartL", "RESTART L / OFF", "RESTART", Toggle, 355.0, 1050.0, 0.0, 0.0, false),
    it("swRestartR", "RESTART R / OFF", "", Toggle, 470.0, 1050.0, 0.0, 0.0, false),
    it("trimP", "PITCH TRIM", "", Atlas("trimP"), 550.0, 1042.0, 92.0, 0.0, false),
    it("trimR", "ROLL TRIM", "", Own(Face::RollTrim), 640.0, 1042.0, 92.0, 0.0, false),
    it("trimY", "YAW TRIM", "", Atlas("trimY"), 750.0, 1042.0, 92.0, 0.0, false),
    // ---- the left wing (environment, gear)
    it(
        "rotTempSel",
        "TEMP IND SELECTOR: R BAY / CKPT / E-BAY / IND",
        "TEMP IND SELECTOR",
        Rotary,
        194.0,
        606.0,
        70.0,
        0.0,
        false,
    ),
    it("tempF", "TEMP deg F", "", Own(Face::TempF), 347.0, 634.0, 119.0, 0.0, false),
    it("knobAutoTemp", "AUTO TEMP: COLD - MED - WARM", "AUTO TEMP", Rotary, 75.0, 666.0, 75.0, 0.0, false),
    it("swRefrigL", "REFRIG L: ON / OFF", "REFRIG", Toggle, 178.0, 688.0, 0.0, 0.0, false),
    it("swRefrigR", "REFRIG R: ON / OFF", "", Toggle, 262.0, 688.0, 0.0, 0.0, false),
    it("swTempMode", "AUTO TEMP / MAN / HOLD, COLD - WARM", "AUTO TEMP", Toggle, 125.0, 790.0, 0.0, 0.0, false),
    it("swDefog", "DEFOG: OPEN / HOLD / CLOSED", "DEFOG", Toggle, 240.0, 781.0, 0.0, 0.0, false),
    it("swDryWet", "DRY / WET", "DRY", Toggle, 197.0, 859.0, 0.0, 0.0, false),
    it("swAntiSkid", "ANTI SKID: ON / OFF", "ANTI SKID", Toggle, 266.0, 859.0, 0.0, 0.0, false),
    it("lampGearL", "LDG GEAR: DN", "DN", Lamp(0x40e060), 34.0, 937.0, 30.0, 0.0, false),
    it("lampGearN", "LDG GEAR (nose)", "", Lamp(0x40e060), 88.0, 906.0, 30.0, 0.0, false),
    it("lampGearR", "LDG GEAR: LKD", "LKD", Lamp(0x40e060), 147.0, 925.0, 30.0, 0.0, false),
    it("btnIndTest", "IND & LT TEST", "IND & LT TEST", Button, 262.0, 941.0, 30.0, 30.0, false),
    it("btnGearSig", "GEAR SIG REL", "GEAR SIG REL", Button, 216.0, 991.0, 30.0, 30.0, false),
    it("gear", "landing gear handle: UP / DN", "UP", GearHandle, 147.0, 1037.0, 0.0, 0.0, false),
    it("swDerich", "FUEL DERICH: ARM / REARM / OFF", "FUEL DERICH", Toggle, 250.0, 1062.0, 0.0, 0.0, false),
    it("cabin", "CABIN ALT (the picture cuts its left edge)", "", Own(Face::Cabin), 37.0, 1050.0, 110.0, 0.0, false),
    // ---- the right wing (fuel)
    it("fuel", "FUEL POUNDS x1000 with totaliser", "", Own(Face::Fuel), 1622.0, 679.0, 197.0, 0.0, true),
    it("liqN", "LIQ N", "", Own(Face::LiqN), 1778.0, 642.0, 100.0, 0.0, false),
    it("liqNL", "LIQ N LITERS", "", Own(Face::LiqNLitres), 1794.0, 748.0, 131.0, 131.0, true),
    it("cg", "CG % MAC", "", Own(Face::Cg), 1594.0, 826.0, 119.0, 0.0, false),
    it("ftank", "FUEL TANK (pressure)", "", Own(Face::FuelTank), 1594.0, 932.0, 119.0, 0.0, false),
    it(
        "lampSeq",
        "AFT TRANSFER / TRANSFER: the tank sequence lights",
        "TRANSFER",
        LampColumn(0xf0e8c8, 7),
        1731.0,
        945.0,
        50.0,
        262.0,
        false,
    ),
    it("swFwdTrans", "FWD TRANS / OFF", "FWD TRANS", Toggle, 1828.0, 867.0, 0.0, 0.0, false),
    it("swFuelDump", "EMER FUEL DUMP / OFF (guarded)", "EMER FUEL DUMP", Guarded, 1853.0, 1020.0, 0.0, 0.0, false),
    it("swIgniter", "IGNITER PURGE", "IGNITER PURGE", Toggle, 1572.0, 1048.0, 0.0, 0.0, false),
    it("swManFuel", "MAN-FUEL AFT TRANS", "MAN-FUEL AFT TRANS", Toggle, 1634.0, 1070.0, 0.0, 0.0, false),
    // ---- the panel's legends that stand alone (group titles)
    it("tAPW", "APW (the pusher / shaker group)", "APW", Title, 330.0, 785.0, 0.0, 0.0, false),
    it("tLdg", "LDG GEAR (group title)", "LDG GEAR", Title, 90.0, 875.0, 0.0, 0.0, false),
    it("tAftTr", "AFT TRANSFER (column title)", "AFT TRANSFER", Title, 1690.0, 860.0, 0.0, 0.0, false),
    it("tRadio", "RADIO CALL (placard under the TDI)", "RADIO CALL", Title, 640.0, 725.0, 0.0, 0.0, false),
    it("tManOr", "MAN O'RIDE AIR REFUEL (placard)", "MAN O'RIDE", Title, 690.0, 262.0, 0.0, 0.0, false),
    it("tJett", "JETTISON - PUSH (the chute's placard)", "JETTISON - PUSH", Title, 395.0, 465.0, 0.0, 0.0, false),
];

/// A title row: an item with no geometry, only its placard (the `t...` ids).
pub fn is_title(i: &Item) -> bool {
    matches!(i.kind, Kind::Title)
}

/// p11 pixels to the panel frame (m): x right, y up, origin the attitude director.
pub fn p2m(x: f64, y: f64) -> [f64; 2] {
    [(x - ORIGIN[0]) / PX_PER_M, -(y - ORIGIN[1]) / PX_PER_M]
}

/// The panel's top edge at photograph x (px), by straight lines between [`TOP`]'s points.
pub fn top_at(x: f64) -> f64 {
    for w in TOP.windows(2) {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        if x >= x0 && x <= x1 {
            return if x1 == x0 { y0.min(y1) } else { y0 + (y1 - y0) * (x - x0) / (x1 - x0) };
        }
    }
    if x < TOP[0][0] { TOP[0][1] } else { TOP[TOP.len() - 1][1] }
}

/// A console panel (estimated from the oblique photographs): its title as read ("" unread), its span along the
/// console from the forward end (m), and what is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsolePanel {
    pub title: &'static str,
    pub z0: f64,
    pub z1: f64,
    /// the inboard and outboard edge across the console (fractions of its width)
    pub u0: f64,
    pub u1: f64,
    pub fill: Fill,
    /// the photograph it was read on
    pub src: &'static str,
}

/// What a console panel carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// the throttle quadrant (its drum and the two levers)
    Quadrant,
    /// named switches, each (id, legend, kind, u, v) in the panel's own fractions
    Items(&'static [(&'static str, &'static str, Kind, f64, f64)]),
    /// a grid of circuit breakers (columns, rows)
    Breakers(usize, usize),
    /// `n` knobs and `m` toggles whose legends could not be read: laid out in rows (the places are not settled)
    Unread(usize, usize),
    /// a blank plate (the museum airframes' removed equipment)
    Blank,
}

/// The pilot's left console, forward to aft (p10's lower left, p12). Width [`CONSOLE_W`].
pub const LEFT_CONSOLE: [ConsolePanel; 9] = [
    ConsolePanel { title: "", z0: 0.0, z1: 0.30, u0: 0.42, u1: 1.0, fill: Fill::Quadrant, src: "p10, p12" },
    ConsolePanel {
        title: "EXHAUST GAS TEMP",
        z0: 0.0,
        z1: 0.12,
        u0: 0.0,
        u1: 0.42,
        fill: Fill::Items(&[
            ("swEgtL", "EXHAUST GAS TEMP L: INCR / HOLD / DECR", Kind::Toggle, 0.3, 0.5),
            ("swEgtR", "EXHAUST GAS TEMP R: INCR / HOLD / DECR", Kind::Toggle, 0.72, 0.5),
        ]),
        src: "p10",
    },
    ConsolePanel {
        title: "INLET AFT BY-PASS",
        z0: 0.12,
        z1: 0.24,
        u0: 0.0,
        u1: 0.42,
        fill: Fill::Items(&[
            ("rotAftBypL", "INLET AFT BY-PASS L: CLOSE / A / B / OPEN", Kind::Rotary, 0.3, 0.5),
            ("rotAftBypR", "INLET AFT BY-PASS R: CLOSE / A / B / OPEN", Kind::Rotary, 0.72, 0.5),
        ]),
        src: "p10",
    },
    ConsolePanel {
        title: "MANUAL MACH",
        z0: 0.24,
        z1: 0.30,
        u0: 0.0,
        u1: 0.42,
        fill: Fill::Items(&[("swManMach", "MANUAL MACH: OFF / AUTO", Kind::Toggle, 0.5, 0.5)]),
        src: "p10",
    },
    ConsolePanel { title: "", z0: 0.30, z1: 0.40, u0: 0.0, u1: 0.5, fill: Fill::Unread(2, 2), src: "p12" },
    ConsolePanel { title: "", z0: 0.30, z1: 0.40, u0: 0.5, u1: 1.0, fill: Fill::Unread(4, 0), src: "p12" },
    ConsolePanel { title: "", z0: 0.40, z1: 0.50, u0: 0.0, u1: 1.0, fill: Fill::Unread(3, 2), src: "p12" },
    ConsolePanel { title: "", z0: 0.50, z1: 0.58, u0: 0.0, u1: 1.0, fill: Fill::Unread(2, 3), src: "p12" },
    ConsolePanel { title: "", z0: 0.58, z1: 0.80, u0: 0.0, u1: 1.0, fill: Fill::Breakers(8, 6), src: "p12" },
];

/// The pilot's right console, forward to aft (p10's lower right, p13).
pub const RIGHT_CONSOLE: [ConsolePanel; 8] = [
    ConsolePanel {
        title: "FUEL QTY IND SELECT",
        z0: 0.0,
        z1: 0.07,
        u0: 0.0,
        u1: 0.6,
        fill: Fill::Items(&[("rotFuelSel", "FUEL QTY IND SELECT: 1 - 6, TOTAL", Kind::Rotary, 0.5, 0.5)]),
        src: "p10",
    },
    ConsolePanel {
        title: "STAB AUG",
        z0: 0.07,
        z1: 0.19,
        u0: 0.0,
        u1: 1.0,
        fill: Fill::Items(&[
            ("swSasP", "STAB AUG PITCH: ON / OFF", Kind::Toggle, 0.3, 0.45),
            ("swSasR", "STAB AUG ROLL: ON / OFF", Kind::Toggle, 0.5, 0.45),
            ("swSasY", "STAB AUG YAW: ON / OFF", Kind::Toggle, 0.7, 0.45),
            ("lampSasP", "STAB AUG PITCH failure lamp", Kind::Lamp(0xffb030), 0.12, 0.25),
            ("lampSasR", "STAB AUG ROLL failure lamp", Kind::Lamp(0xffb030), 0.12, 0.65),
            ("lampSasY", "STAB AUG YAW failure lamp", Kind::Lamp(0xffb030), 0.88, 0.45),
            ("btnLtsTest", "LTS TEST", Kind::Button, 0.5, 0.85),
        ]),
        src: "p10, p13",
    },
    ConsolePanel {
        title: "AUTOPILOT",
        z0: 0.19,
        z1: 0.31,
        u0: 0.0,
        u1: 1.0,
        fill: Fill::Items(&[
            ("swApMach", "MACH HOLD / KEAS HOLD", Kind::Toggle, 0.28, 0.3),
            ("swApNav", "AUTO NAV", Kind::Toggle, 0.5, 0.3),
            ("swApHdg", "HEADING HOLD", Kind::Toggle, 0.72, 0.3),
            ("knobApTurn", "ROLL / TURN", Kind::Rotary, 0.72, 0.75),
            ("knobApTrim", "PITCH TRIM wheel", Kind::Knob, 0.2, 0.75),
        ]),
        src: "p10, p13",
    },
    ConsolePanel {
        title: "PREFLIGHT BIT",
        z0: 0.0,
        z1: 0.07,
        u0: 0.6,
        u1: 1.0,
        fill: Fill::Items(&[("swBit", "(legend partly read) ... PREFLIGHT BIT, red guard", Kind::Guarded, 0.5, 0.5)]),
        src: "p10",
    },
    ConsolePanel { title: "", z0: 0.31, z1: 0.41, u0: 0.0, u1: 0.55, fill: Fill::Unread(3, 1), src: "p13" },
    ConsolePanel { title: "", z0: 0.31, z1: 0.41, u0: 0.55, u1: 1.0, fill: Fill::Unread(2, 2), src: "p13" },
    ConsolePanel { title: "EMER AC", z0: 0.41, z1: 0.55, u0: 0.0, u1: 1.0, fill: Fill::Breakers(6, 5), src: "p13" },
    ConsolePanel {
        title: "ESSENTIAL AC",
        z0: 0.55,
        z1: 0.80,
        u0: 0.0,
        u1: 1.0,
        fill: Fill::Breakers(6, 8),
        src: "p13",
    },
];

/// The consoles' width and length (m), and their top below the eye and forward end ahead of it (estimated from p10,
/// p12, p13 against the 2 ATI dials beside them).
pub const CONSOLE_W: f64 = 0.20;
pub const CONSOLE_L: f64 = 0.80;
pub const CONSOLE_DROP: f64 = 0.50;
pub const CONSOLE_FWD: f64 = 0.55;

/// One item of the RSO's forward panel: (id, legend as read, kind, x, y m in the panel frame (origin the display's
/// centre), case width m, height m (0 round)). Estimated on p9 (61-7975) against the 2 ATI dials of its left column.
pub type RsoItem = (&'static str, &'static str, Kind, f64, f64, f64, f64);

pub const RSO_PANEL: [RsoItem; 15] = [
    ("rsoCg", "CG % MAC (red arc)", Kind::Own(Face::Cg), -0.205, 0.17, 0.052, 0.0),
    ("rsoFwdTr", "FWD TRANSFER (push-light, orange)", Kind::Lamp(0xff8020), -0.225, 0.115, 0.022, 0.0),
    ("rsoLox", "LIQUID OXYGEN (legend partly read)", Kind::Own(Face::Lox), -0.165, 0.10, 0.052, 0.0),
    ("rsoCabin", "CABIN ALT (legend partly read)", Kind::Own(Face::Cabin), -0.215, 0.045, 0.052, 0.0),
    ("rsoClock", "60-tick dial, numerals unread: a clock", Kind::Atlas("clock"), -0.155, 0.025, 0.052, 0.0),
    ("rsoBlank", "black plate (removed equipment)", Kind::Button, -0.20, -0.035, 0.06, 0.05),
    ("rsoAtt", "toggle (legend unread)", Kind::Toggle, -0.215, -0.09, 0.0, 0.0),
    ("rsoCamera", "CAMERA ... rotary (legend partly read)", Kind::Rotary, -0.165, -0.115, 0.04, 0.0),
    ("rsoFaceHeat", "FACE HEAT rheostat", Kind::Rotary, -0.225, -0.15, 0.04, 0.0),
    ("rsoGreen", "green lamp (legend unread)", Kind::Lamp(0x40e060), -0.19, -0.165, 0.014, 0.0),
    (
        "rsoDial2",
        "dial right of the display (face unread): an altimeter repeater here, unverified",
        Kind::Atlas("alt"),
        0.17,
        0.17,
        0.052,
        0.0,
    ),
    ("rsoSw2", "toggle right of the display (legend unread)", Kind::Toggle, 0.17, 0.115, 0.0, 0.0),
    ("rsoKnob1", "knob on the display's lower edge (legend unread)", Kind::Knob, 0.125, -0.07, 0.026, 0.0),
    ("rsoKnob2", "knob on the display's lower edge (legend unread)", Kind::Knob, 0.105, -0.105, 0.022, 0.0),
    ("rsoKnob3", "knob on the display's lower edge (legend unread)", Kind::Knob, 0.075, -0.13, 0.022, 0.0),
];

/// The RSO's viewsight (a round screen under its hood) and display (a rectangle) on the forward panel (m, panel frame),
/// estimated from p9: (x, y, radius) and (x, y, w, h).
pub const RSO_SIGHT: [f64; 3] = [-0.02, 0.215, 0.105];
pub const RSO_DISPLAY: [f64; 4] = [0.0, 0.0, 0.22, 0.20];
/// The RSO's panel outline (m, panel frame), estimated from p9.
pub const RSO_OUTLINE: [[f64; 2]; 8] = [
    [-0.26, -0.20],
    [-0.26, 0.21],
    [-0.15, 0.33],
    [0.11, 0.33],
    [0.22, 0.24],
    [0.22, -0.20],
    [0.0, -0.22],
    [-0.13, -0.22],
];

/// The RSO's consoles (p2, p9): the right one carries the lighting panel (legends partly read) and, aft, the NOSE
/// optical bar camera panel the port draws (its place on the console is not settled by any photograph); the left one
/// shows blank plates on every museum airframe photographed (its sensor panels are not sourced).
pub const RSO_RIGHT: [ConsolePanel; 3] = [
    ConsolePanel {
        title: "LIGHTS",
        z0: 0.0,
        z1: 0.22,
        u0: 0.0,
        u1: 1.0,
        fill: Fill::Unread(12, 4),
        src: "p9 (legends partly read: NAV INST, SEAT, SPOT, WARN LTS, HOT BUS FUEL QTY)",
    },
    ConsolePanel { title: "", z0: 0.22, z1: 0.34, u0: 0.0, u1: 1.0, fill: Fill::Blank, src: "p9" },
    ConsolePanel { title: "", z0: 0.34, z1: 0.60, u0: 0.0, u1: 1.0, fill: Fill::Blank, src: "p2" },
];
pub const RSO_LEFT: [ConsolePanel; 3] = [
    ConsolePanel { title: "", z0: 0.0, z1: 0.2, u0: 0.0, u1: 1.0, fill: Fill::Blank, src: "p9" },
    ConsolePanel { title: "", z0: 0.2, z1: 0.4, u0: 0.0, u1: 1.0, fill: Fill::Blank, src: "p9" },
    ConsolePanel { title: "", z0: 0.4, z1: 0.6, u0: 0.0, u1: 1.0, fill: Fill::Blank, src: "p2" },
];
