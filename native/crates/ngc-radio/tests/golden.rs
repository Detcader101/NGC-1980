use ngc_golden::{Golden, Tol, compare};
use ngc_radio::delivery::{Delivery, delivery_for, speech_ssml, speech_text};
use ngc_radio::{commands as c, phrases as p};
#[test]
fn delivery_all_golden_inputs() {
    let mut got = Vec::new();
    let mut want = Vec::new();
    let mut count = 0;
    for case in Golden::load("radio/delivery.reference.json").cases() {
        let args = &case["input"]["args"];
        let output = &case["output"];
        match case["input"]["fn"].as_str().unwrap() {
            "deliveryFor" => {
                let who = args[0].as_str().map(str::to_string).unwrap_or_else(|| args[0].to_string());
                let d = delivery_for(&who, args[1].as_str().unwrap(), args[2].as_bool().unwrap());
                assert_eq!(d.voice, output["voice"].as_str().unwrap());
                assert_eq!(d.female, output["female"].as_bool().unwrap());
                assert_eq!(d.urgent, output["urgent"].as_bool().unwrap());
                got.extend([d.rate, d.pitch]);
                want.extend([output["rate"].as_f64().unwrap(), output["pitch"].as_f64().unwrap()]);
            }
            "speechText" => assert_eq!(speech_text(args[0].as_str().unwrap()), output.as_str().unwrap()),
            "speechSSML" => {
                let d = &args[1];
                let delivery = Delivery {
                    female: d["female"].as_bool().unwrap(),
                    voice: "unused",
                    rate: d["rate"].as_f64().unwrap(),
                    pitch: d["pitch"].as_f64().unwrap(),
                    urgent: d["urgent"].as_bool().unwrap(),
                };
                assert_eq!(speech_ssml(args[0].as_str().unwrap(), &delivery), output.as_str().unwrap());
            }
            other => panic!("unreplayed delivery operation {other}"),
        }
        count += 1;
    }
    assert_eq!(count, 106);
    let stats = compare("delivery", &got, &want, Tol::EXACT);
    println!("{}", stats.summary());
    stats.assert_ok();
}

#[test]
fn every_command_golden_case() {
    let mut count = 0;
    for case in Golden::load("radio/commands.reference.json").cases() {
        let a = &case["input"]["args"];
        let got = match case["input"]["fn"].as_str().unwrap() {
            "radioWords" => serde_json::Value::from(c::radio_words(&c::js_string(&a[0]))),
            "radioNumber" => serde_json::Value::from(c::radio_number(&c::js_string(&a[0]))),
            "ordersFor" => serde_json::Value::Array(c::orders_for(&a[0], a[1].as_array().unwrap())),
            "commandCall" => serde_json::Value::from(c::command_call(&a[0], &a[1])),
            "parseCommand" => {
                c::parse_command(a[0].as_str().unwrap(), a[1].as_array().unwrap(), a[2].as_array().unwrap())
            }
            "selectCommand" => {
                c::select_command(a[0].as_array().unwrap(), a[1].as_array().unwrap(), a[2].as_array().unwrap())
            }
            other => panic!("unreplayed command operation {other}"),
        };
        assert_eq!(got, case["output"], "{}", case["name"]);
        count += 1;
    }
    assert_eq!(count, 55);
    println!("commands: {count} cases, exact strings/booleans/records");
}
#[test]
fn every_phrase_golden_case() {
    let mut count = 0;
    for case in Golden::load("radio/phrases.reference.json").cases() {
        let a = &case["input"]["args"];
        let got = match case["input"]["fn"].as_str().unwrap() {
            "PHRASES" => (*p::PHRASES).clone(),
            "RW_SIGNALS" => (*p::RW_SIGNALS).clone(),
            "count" => p::count(&p::PHRASES),
            "digits" => serde_json::Value::from(p::digits(&c::js_string(&a[0]))),
            "metres" => serde_json::Value::from(p::metres(a[0].as_f64().unwrap())),
            "clock" => serde_json::Value::from(p::clock(a[0].as_f64().unwrap())),
            "fireDir" => serde_json::Value::from(p::fire_dir(a[0].as_f64().unwrap())),
            "fuelCall" => serde_json::Value::from(p::fuel_call(a[0].as_f64().unwrap())),
            "fill" => serde_json::Value::from(p::fill(a[0].as_str().unwrap(), &a[1])),
            other => panic!("unreplayed phrase operation {other}"),
        };
        assert_eq!(got, case["output"], "{}", case["name"]);
        count += 1;
    }
    assert_eq!(count, 59);
    println!("phrases: {count} cases, exact dialogue/strings/counts");
}
