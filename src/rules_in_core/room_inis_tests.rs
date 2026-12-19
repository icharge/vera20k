//! The tests of `rules::room_inis` that run against the engine (moved from
//! its inline `tests` module, which the rules crate cannot build).

use crate::assets::asset_manager::AssetManager;
use crate::assets::asset_manager::{
    MediaArchiveMode,
    test_support::{TestDirectory, audio_test_install},
};
use crate::rules::retail_sources::ShippedInis;
use crate::rules::room_inis::official::OfficialRuleset;
use crate::rules::room_inis::*;
use crate::util::base64::base64_encode;
use crate::util::sha256::sha256_hex;

#[test]
fn stock_room_uses_the_guests_retail_archives_under_loose_overrides() {
    let baseline = b"[General]\nBuildSpeed=.70\n";
    let art = b"[UNIT]\nFrames=1\n";
    let ai = b"[AI]\nValue=1\n";
    let open = |label: &str, edited: bool| {
        let dir = audio_test_install(label);
        let archive = crate::map::source::test_support::make_new_format_mix_bytes(&[
            ("rulesmd.ini", &baseline[..]),
            ("artmd.ini", &art[..]),
            ("aimd.ini", &ai[..]),
        ]);
        std::fs::write(dir.path().join("expandmd01.mix"), archive).unwrap();
        if edited {
            std::fs::write(dir.path().join("rulesmd.ini"), "[General]\nBuildSpeed=9\n").unwrap();
        }
        let assets =
            AssetManager::with_mod(dir.path(), None, MediaArchiveMode::STOCK_DIGITAL).unwrap();
        (dir, assets)
    };
    let (_h, host) = open("host-stock-inis", false);
    let (_g, guest) = open("guest-edited-inis", true);
    let pack = RoomIniPack::capture(&host, "", true).unwrap();
    let wire: Sources = serde_json::from_slice(&pack.bytes).unwrap();
    assert!(matches!(wire.roots[0], Some(Content::Retail(_))));
    let bound = BoundRoomInis::bind(&guest, &pack.manifest, &pack.bytes, "").unwrap();
    assert_eq!(bound.raw("RULESMD.INI"), Some(Some(&baseline[..])));
}

/// YuriNET's phase 0 question: a mod that packs its own rules, art and AI
/// INIs in a `.mix` of its folder plays the room's pinned files online, not
/// the ones in its archive. The pin answers before any loose file or archive
/// (`AssetStore::get`), so where the copies come from does not matter.
#[test]
fn a_mods_inis_packed_in_a_mix_are_replaced_by_the_rooms_pinned_files() {
    let baseline = b"[General]\nBuildSpeed=.70\n";
    let art = b"[UNIT]\nFrames=1\n";
    let ai = b"[AI]\nValue=1\n";
    let stock = crate::map::source::test_support::make_new_format_mix_bytes(&[
        ("rulesmd.ini", &baseline[..]),
        ("artmd.ini", &art[..]),
        ("aimd.ini", &ai[..]),
    ]);
    let host_dir = audio_test_install("host-mod-mix-inis");
    std::fs::write(host_dir.path().join("expandmd01.mix"), &stock).unwrap();
    let host =
        AssetManager::with_mod(host_dir.path(), None, MediaArchiveMode::STOCK_DIGITAL).unwrap();

    let modded_rules = b"[General]\nBuildSpeed=9\n";
    let modded_art = b"[UNIT]\nFrames=99\n";
    let modded_ai = b"[AI]\nValue=99\n";
    let guest_dir = audio_test_install("guest-mod-mix-inis");
    std::fs::write(guest_dir.path().join("expandmd01.mix"), &stock).unwrap();
    let mod_dir = TestDirectory::new("guest-mod-mix-inis-mod");
    std::fs::write(
        mod_dir.path().join("expandmd50.mix"),
        crate::map::source::test_support::make_new_format_mix_bytes(&[
            ("rulesmd.ini", &modded_rules[..]),
            ("artmd.ini", &modded_art[..]),
            ("aimd.ini", &modded_ai[..]),
        ]),
    )
    .unwrap();
    let mut guest = AssetManager::with_mod(
        guest_dir.path(),
        Some(mod_dir.path()),
        MediaArchiveMode::STOCK_DIGITAL,
    )
    .unwrap();
    // Offline the mod's archive wins over the stock one.
    assert_eq!(guest.get("rulesmd.ini").as_deref(), Some(&modded_rules[..]));
    assert_eq!(guest.get("artmd.ini").as_deref(), Some(&modded_art[..]));
    assert_eq!(guest.get("aimd.ini").as_deref(), Some(&modded_ai[..]));

    let pack = RoomIniPack::capture(&host, "", true).unwrap();
    let bound = BoundRoomInis::bind(&guest, &pack.manifest, &pack.bytes, "").unwrap();
    guest.room_inis = Some(std::sync::Arc::new(bound));
    // Online, in a room that pins the host's files, every lookup reads the pin.
    for (name, pinned) in [
        ("rulesmd.ini", &baseline[..]),
        ("ARTMD.INI", &art[..]),
        ("aimd.ini", &ai[..]),
    ] {
        assert_eq!(guest.get(name).as_deref(), Some(pinned), "{name}");
        assert_eq!(guest.get_ref(name), Some(pinned), "{name}");
    }
}

#[test]
fn text_dependencies_must_match_locally_and_never_travel_with_room_inis() {
    let open = |label: &str, value: &str| {
        let dir = TestDirectory::new(label);
        for (file, text) in [
            (
                "rulesmd.ini",
                "[#include]\n1=extra.txt\n[General]\nValue=base\n",
            ),
            ("artmd.ini", "[Art]\nA=1\n"),
            ("aimd.ini", "[AI]\nA=1\n"),
            ("extra.txt", value),
        ] {
            std::fs::write(dir.path().join(file), text).unwrap();
        }
        let assets = AssetManager::from_loose_root_with_ares_for_test(dir.path());
        (dir, assets)
    };
    let original = "[General]\nValue=local_dependency_34\n";
    let (_h, host) = open("host-text-include", original);
    let (_g, guest) = open("guest-text-include", original);
    let (_d, different) = open("different-text-include", "[General]\nValue=other\n");
    let pack = RoomIniPack::capture(&host, "", true).unwrap();
    assert!(!String::from_utf8_lossy(&pack.bytes).contains(&base64_encode(original.as_bytes())));
    let bound = BoundRoomInis::bind(&guest, &pack.manifest, &pack.bytes, "").unwrap();
    let ini = &bound.get("rulesmd.ini").unwrap().as_ref().unwrap().ini;
    assert_eq!(
        ini.section("General").unwrap().get_for_test("Value"),
        Some("local_dependency_34")
    );
    assert!(BoundRoomInis::bind(&different, &pack.manifest, &pack.bytes, "").is_err());
}

#[test]
fn encrypted_included_room_ini_preserves_encrypted_mod_rejection_reason() {
    use crate::util::content_crypt::testing::{install_xor, seal};

    install_xor();
    let dir = TestDirectory::new("encrypted-room-include");
    std::fs::write(
        dir.path().join("rulesmd.ini"),
        "[#include]\n1=secret.ini\n[General]\nValue=root\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("artmd.ini"), "[Art]\nA=1\n").unwrap();
    std::fs::write(dir.path().join("aimd.ini"), "[AI]\nA=1\n").unwrap();
    std::fs::write(
        dir.path().join("secret.ini"),
        seal(b"[General]\nValue=secret\n", 64, 0x2a),
    )
    .unwrap();
    let assets = AssetManager::from_loose_root_with_ares_for_test(dir.path());
    let error = RoomIniPack::capture(&assets, "", true)
        .err()
        .expect("encrypted included INI must be refused");
    let message = error.to_string();
    assert!(
        message.contains("encrypted mod"),
        "expected encrypted mod reason, got: {message}"
    );
    assert!(
        !message.contains("too large"),
        "encrypted include error must not collapse into size limit: {message}"
    );
}

#[test]
fn include_expansion_uses_the_hosts_present_and_missing_files() {
    let open = |label: &str, extra: bool| {
        let dir = TestDirectory::new(label);
        for (file, text) in [
            (
                "rulesmd.ini",
                "[#include]\n1=host.ini\n2=optional.ini\n[General]\nValue=root\n",
            ),
            ("host.ini", "[General]\nValue=host\n"),
            ("aimd.ini", "[AI]\nX=1\n"),
            ("artmd.ini", "[Art]\nY=1\n"),
        ] {
            std::fs::write(dir.path().join(file), text).unwrap();
        }
        if extra {
            std::fs::write(dir.path().join("optional.ini"), "[General]\nValue=guest\n").unwrap();
        }
        let assets = AssetManager::from_loose_root_with_ares_for_test(dir.path());
        (dir, assets)
    };
    let (_h, host) = open("host-includes", false);
    let (_g, guest) = open("guest-includes", true);
    let pack = RoomIniPack::capture(&host, "", true).unwrap();
    let bound = BoundRoomInis::bind(&guest, &pack.manifest, &pack.bytes, "").unwrap();
    assert_eq!(
        bound
            .get("rulesmd.ini")
            .unwrap()
            .as_ref()
            .unwrap()
            .ini
            .section("General")
            .unwrap()
            .get_for_test("Value"),
        Some("host")
    );
    assert_eq!(bound.raw("optional.ini"), Some(None));
    let mut wire: Sources = serde_json::from_slice(&pack.bytes).unwrap();
    wire.includes
        .insert("unused.ini".into(), Content::File(String::new()));
    let bytes = serde_json::to_vec(&wire).unwrap();
    let manifest = RoomIniManifest {
        byte_length: bytes.len(),
        source_sha256: sha256_hex(&bytes),
    };
    assert!(BoundRoomInis::bind(&guest, &manifest, &bytes, "").is_err());
}

#[test]
fn official_ruleset_accepts_ra2_roots_rejects_mixed_or_custom_roots_and_checks_edition() {
    use crate::rules::room_inis::official::OfficialFile;
    use crate::util::ini_roots::IniRoots;

    let file = |name: &str| {
        Some(OfficialFile {
            name: name.to_owned(),
            byte_length: 12,
            source_sha256: "11".repeat(32),
        })
    };
    let pin = |files: [Option<OfficialFile>; 5]| OfficialRuleset {
        version: "ra2-1.006-v1".into(),
        source_sha256: "22".repeat(32),
        byte_length: 128,
        files,
    };

    let ra2 = pin([
        file("rules.ini"),
        file("art.ini"),
        file("ai.ini"),
        file("mpbattle.ini"),
        None,
    ]);
    ra2.validate("MPBattle.ini").unwrap();
    assert!(ra2.matches_gameplay_roots(&IniRoots::ra2()));
    assert!(!ra2.matches_gameplay_roots(&IniRoots::default()));

    let yr = pin([
        file("rulesmd.ini"),
        file("artmd.ini"),
        file("aimd.ini"),
        file("mpbattlemd.ini"),
        None,
    ]);
    yr.validate("MPBattleMD.ini").unwrap();
    assert!(yr.matches_gameplay_roots(&IniRoots::default()));
    assert!(!yr.matches_gameplay_roots(&IniRoots::ra2()));

    let mixed = pin([
        file("rules.ini"),
        file("artmd.ini"),
        file("ai.ini"),
        file("mpbattle.ini"),
        None,
    ]);
    assert!(mixed.validate("MPBattle.ini").is_err());

    let custom = pin([
        file("my-rules.ini"),
        file("art.ini"),
        file("ai.ini"),
        file("mpbattle.ini"),
        None,
    ]);
    assert!(custom.validate("MPBattle.ini").is_err());
    assert!(!custom.matches_gameplay_roots(&IniRoots::ra2()));
}

#[test]
fn retail_ra2_modes_and_local_pack_build_from_ra2_local_mix() {
    use crate::rules::room_inis::official::OfficialFile;
    use crate::util::ini_roots::{IniProfile, IniRootConfig};
    let Some((retail_dir, _)) = crate::rules::retail_ini_fixture::retail_assets() else {
        return;
    };
    let assets = AssetManager::with_mod(&retail_dir, None, MediaArchiveMode::STOCK_DIGITAL)
        .unwrap()
        .with_ini_roots(&IniRootConfig {
            profile: IniProfile::Ra2,
            ..Default::default()
        })
        .unwrap();
    let modes = crate::skirmish_modes::skirmish_modes_from_assets(&assets).unwrap();
    assert_eq!(modes.len(), 8);
    let shipped = ShippedInis::new(&assets);
    for mode in &modes {
        let expected =
            crate::skirmish_launch::SkirmishLaunchMode::stock_ra2(mode.id).expect("RA2 mode");
        assert_eq!(
            crate::skirmish_launch::SkirmishLaunchMode::from_game_mode(mode),
            expected
        );
        let names = [
            "rules.ini",
            "art.ini",
            "ai.ini",
            &mode.override_file.to_ascii_lowercase(),
            "langrule.ini",
        ];
        let mut files: [Option<OfficialFile>; 5] = [None, None, None, None, None];
        let mut roots = [None, None, None, None, None];
        for (i, name) in names.iter().enumerate() {
            if *name == "langrule.ini" {
                continue;
            }
            let (archive, bytes) = shipped.shipped(name).expect("shipped RA2 INI");
            assert_eq!(archive, "ra2.mix");
            files[i] = Some(OfficialFile {
                name: (*name).to_owned(),
                byte_length: bytes.len(),
                source_sha256: sha256_hex(bytes),
            });
            roots[i] = Some(Content::File(base64_encode(bytes)));
        }
        let bytes = serde_json::to_vec(&Sources {
            version: 1,
            names: names.map(str::to_owned),
            roots,
            includes: Default::default(),
            mod_rules: false,
        })
        .unwrap();
        let pin = OfficialRuleset {
            version: "ra2-1.006-v1".into(),
            source_sha256: sha256_hex(&bytes),
            byte_length: bytes.len(),
            files,
        };
        let pack = pin
            .local_pack(&assets, &mode.override_file)
            .unwrap()
            .expect("retail RA2 local_pack");
        assert_eq!(pack.manifest, pin.manifest());
        let bound = BoundRoomInis::bind_for_room(
            &assets,
            &pack.manifest,
            &pack.bytes,
            &mode.override_file,
            true,
        )
        .unwrap();
        assert!(bound.get("rules.ini").is_some_and(Option::is_some));
    }
}
