use nanomidiplayer_rust::{config,engine,midi};
use serde_json::{Value,json};

#[test]
fn reference_mido_fixtures() {
    let expected:Value=serde_json::from_str(include_str!("fixtures/expected_mido.json")).unwrap();
    for (name,data) in [("tempo_multitrack.mid",include_bytes!("fixtures/tempo_multitrack.mid").as_slice()),("drums_sustain.mid",include_bytes!("fixtures/drums_sustain.mid").as_slice())] {
        let song=midi::parse(data).unwrap();let exp=&expected[name];
        assert!((song.duration.as_secs_f64()-exp["duration"].as_f64().unwrap()).abs()<1e-6);
        let events=exp["events"].as_array().unwrap();assert_eq!(song.events.len(),events.len());
        for (actual,expected) in song.events.iter().zip(events){
            assert!((actual.at.as_secs_f64()-expected["seconds"].as_f64().unwrap()).abs()<1e-6);
            let bytes:Vec<_>=expected["bytes"].as_array().unwrap().iter().map(|v|v.as_u64().unwrap() as u8).collect();
            assert_eq!(&actual.message.bytes()[..actual.message.len as usize],bytes.as_slice());
        }
    }
}
#[test]
fn piano_ranges_and_modifiers(){let mut cfg=config::defaults()["midiPlayer"].clone();assert_eq!(engine::piano_key(&cfg,36),Some(("1".into(),None)));assert_eq!(engine::piano_key(&cfg,37),Some(("1".into(),Some("shift"))));assert_eq!(engine::piano_key(&cfg,54),Some(("q".into(),Some("shift"))));assert_eq!(engine::piano_key(&cfg,21),Some(("1".into(),Some("ctrl"))));assert_eq!(engine::piano_key(&cfg,108),Some(("j".into(),Some("ctrl"))));assert!(engine::piano_key(&cfg,20).is_none());assert!(engine::piano_key(&cfg,109).is_none());cfg["88Keys"]=json!(false);assert!(engine::piano_key(&cfg,21).is_none());assert!(engine::piano_key(&cfg,108).is_none());cfg["pianoMap"]["61keyMap"]["60"]=json!("z");assert_eq!(engine::piano_key(&cfg,60),Some(("z".into(),None)));}
#[test]
fn all_default_drums(){let cfg=config::defaults()["drumsMacro"].clone();for (note,expected) in [(35,"b"),(36,"n"),(37,"s"),(38,"c"),(39,"a"),(40,"v"),(42,"x"),(44,"m"),(45,"g"),(46,"z"),(47,"d"),(48,"d"),(49,"r"),(50,"f"),(51,"u"),(52,"o"),(53,"i"),(55,"e"),(57,"w"),(60,"g"),(62,"h")]{assert_eq!(engine::drum_key(&cfg,note).as_deref(),Some(expected));}assert!(engine::drum_key(&cfg,99).is_none());}
#[test]
fn velocity_matches_original_algorithm(){let cfg=config::defaults()["midiPlayer"].clone();let expected:Value=serde_json::from_str(include_str!("fixtures/velocity_reference.json")).unwrap();for velocity in 0..=127{assert_eq!(engine::velocity_key(&cfg,velocity).as_deref(),expected[velocity as usize].as_str());}}
#[test]
fn note_on_zero_and_validation(){assert!(midi::Message::from_bytes(&[0x90,60,0]).unwrap().off());assert!(midi::Message::from_bytes(&[0x90,60,1]).unwrap().on());assert!(midi::Message::from_bytes(&[0x90,60]).is_none());assert!(midi::Message::from_bytes(&[0x90,128,1]).is_none());assert_eq!(midi::Message::from_bytes(&[0xc0,12]).unwrap().len,2);assert!(midi::parse(b"bad file").is_err());}
#[test]
fn config_merges_without_overwriting_user_values(){let mut existing=json!({"midiPlayer":{"velocity":true,"pianoMap":{"61keyMap":{"60":"X"}}},"custom":123});config::merge_missing(&mut existing,&config::defaults());assert_eq!(existing["midiPlayer"]["velocity"],true);assert_eq!(existing["midiPlayer"]["pianoMap"]["61keyMap"]["60"],"X");assert_eq!(existing["midiPlayer"]["pianoMap"]["61keyMap"]["36"],"1");assert_eq!(existing["custom"],123);assert_eq!(existing["hotkeys"]["play"],"f1");}
#[test]
fn timestamps(){assert_eq!(midi::format_time(0.0),"0:00:00");assert_eq!(midi::format_time(3661.9),"1:01:01");}

#[test]
fn invalid_config_types_are_repaired_and_custom_values_preserved(){
    let mut v=json!({"midiPlayer":false,"hotkeys":{"play":123,"stop":"f8"},"appUI":{"console":"true"},"custom":42});
    assert!(config::repair_schema(&mut v,&config::defaults()));
    assert!(v["midiPlayer"].is_object());assert_eq!(v["hotkeys"]["play"],"f1");
    assert_eq!(v["hotkeys"]["stop"],"f8");assert_eq!(v["appUI"]["console"],true);assert_eq!(v["custom"],42);
    assert!(!config::repair_schema(&mut v,&config::defaults()));
}
#[test]
fn invalid_config_is_backed_up_and_can_be_saved_twice(){
    let dir=std::env::temp_dir().join(format!("nano-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();let path=dir.join("config.json");
    let old=b"{\"midiPlayer\": false}";std::fs::write(&path,old).unwrap();
    let (mut cfg,warning,allowed)=config::load_config(&dir);assert!(warning.is_some());assert!(allowed);
    let backup=std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).find(|f|f.file_name().to_string_lossy().starts_with("config.corrupt.")).unwrap();
    assert_eq!(std::fs::read(backup.path()).unwrap().as_slice(),old);
    config::write_json(&path,&cfg).unwrap();cfg["appUI"]["console"]=json!(false);config::write_json(&path,&cfg).unwrap();
    assert_eq!(config::read_json(&path).unwrap()["appUI"]["console"],false);std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn shift_symbols_do_not_depend_on_adjacent_custom_key(){
    let mut cfg=config::defaults()["midiPlayer"].clone();cfg["pianoMap"]["61keyMap"]["36"]=json!("x");
    assert_eq!(engine::piano_key(&cfg,37),Some(("1".into(),Some("shift"))));
}
