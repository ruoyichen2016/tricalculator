//! End-to-end integration tests for `pcgen-tex`:
//! - TeX/Lua injection fuzzing & Wall 2 raw unescaped primitive-seal verification
//! - `SnapshotDomain` suppression parity (isolated, CoreStats cascade, unattributed)
//! - Live `/usr/bin/lualatex` 4-page compilation for BOTH `NeoArcane` and `InkSaver`
//! - Consecutive-run SHA-256 byte determinism proof

use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
use pcgen_core::class_play::PactQuality;
use pcgen_core::coords::CutId;
use pcgen_core::druid::AnimalCompanionStatistics;
use pcgen_core::equipment::EquipSlot;
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::weapon_modes::{
    CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
};
use pcgen_core::{BuildProvenance, DomainSpell, EquipmentDefinition};
use pcgen_engine_core::{
    BoundVestigeSnapshot, CharacterSnapshot, CompanionSnapshot, IncarnumSnapshot,
    MartialAdeptSnapshot, MartialTrackSnapshot, PactBindingSnapshot, SnapshotDomain,
};
use pcgen_tex::{
    compile_raw_tex_bytes, compile_sheet_pdf_with_extras, render_sheet, render_sheet_with_extras,
    ArcanistRackView, ChargeSlotView, CompileConfig, CurrencyPurse, FeatureTreeEntry,
    MechanismCardView, SecureTempDir, SheetExtras, SheetTheme, SituationalSkillMod,
    SubordinateStratumView, TexExportConfig,
};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

fn extract_pdf_text(pdf_bytes: &[u8]) -> String {
    let dir = match SecureTempDir::create(None) {
        Ok(d) => d,
        Err(err) => panic!("failed to create temp dir for pdftotext: {err}"),
    };
    let pdf_path = dir.path().join("inspect.pdf");
    if let Err(err) = fs::write(&pdf_path, pdf_bytes) {
        panic!("failed to write inspect.pdf: {err}");
    }
    let output = match Command::new("pdftotext").arg(&pdf_path).arg("-").output() {
        Ok(o) => o,
        Err(err) => panic!("failed to invoke pdftotext: {err}"),
    };
    assert!(
        output.status.success(),
        "pdftotext failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn sample_equipment() -> Vec<EquipmentDefinition> {
    let mut armor = EquipmentDefinition::new("mithral_shirt", "Mithral Chain Shirt +2");
    armor.cost_gp = 5100.0;
    armor.weight_lb = 10.0;
    armor.armor_bonus = 6;
    armor.max_dex_bonus = Some(6);
    armor.armor_check_penalty = 0;
    armor.arcane_failure_percent = Some(10);
    armor.slot = EquipSlot::Body;
    armor.location = Some("Equipped".to_string());
    armor.material = Some("Mithral".to_string());

    let mut staff = EquipmentDefinition::new("staff_fire", "Staff of Fire");
    staff.cost_gp = 18950.0;
    staff.weight_lb = 5.0;
    staff.type_tags = vec!["Staff".to_string(), "Magic".to_string()];
    staff.base_item = Some("Staff".to_string());
    staff.slot = EquipSlot::Weapon;
    staff.location = Some("Carried".to_string());

    vec![armor, staff]
}

fn sample_wolf_companion() -> CompanionSnapshot {
    let wolf_stats = AnimalCompanionStatistics {
        armor_class: Some(21),
        touch_armor_class: Some(13),
        skill_ranks_half: BTreeMap::new(),
        unallocated_skill_points: 0,
        total_hit_dice: 6,
        hit_points: 52,
        scores: BTreeMap::from([
            ("STR".to_string(), 16),
            ("DEX".to_string(), 15),
            ("CON".to_string(), 15),
        ]),
        base_attack_bonus: 4,
        fortitude: 7,
        reflex: 7,
        will: 3,
        natural_armor: 4,
        additional_skill_points: 0,
        additional_feat_slots: 0,
        unassigned_feat_slots: 0,
        unassigned_ability_increases: 0,
    };

    CompanionSnapshot {
        animal_statistics: Some(wolf_stats),
        bonus_tricks: 3,
        companion_type: "Animal Companion".to_string(),
        master_level: 7,
        race_id: Some("Timber Wolf".to_string()),
        hit_dice_bonus: 4,
        spell_resistance: Some(14),
        abilities: vec![
            "Link".to_string(),
            "Share Spells".to_string(),
            "Evasion".to_string(),
        ],
        armor_class_bonus: 4,
        stat_adjustments: BTreeMap::new(),
        traits: Default::default(),
    }
}

fn sample_non_vancian() -> (MartialAdeptSnapshot, PactBindingSnapshot, IncarnumSnapshot) {
    let martial = MartialAdeptSnapshot {
        tracks: vec![MartialTrackSnapshot {
            class_id: "Warblade".to_string(),
            initiator_level: 7,
            max_maneuver_level: 4,
            disciplines: vec!["Diamond Mind".to_string(), "Iron Heart".to_string()],
            maneuvers_known_limit: 6,
            maneuvers_readied_limit: 4,
            stances_known_limit: 2,
            granted_maneuvers: 0,
            known_maneuvers: vec![],
            known_stances: vec![],
        }],
        disciplines: vec!["Diamond Mind".to_string(), "Iron Heart".to_string()],
        highest_initiator_level: 7,
        max_maneuver_level: 4,
        total_readied_limit: 4,
        readied_maneuvers: vec!["Iron Heart Surge".to_string(), "Emerald Razor".to_string()],
        expended_maneuvers: vec![],
        available_maneuvers: vec!["Iron Heart Surge".to_string(), "Emerald Razor".to_string()],
        active_stance: Some("Punishing Stance".to_string()),
    };

    let pact = PactBindingSnapshot {
        effective_binder_level: 4,
        binding_check_bonus: 9,
        max_vestige_level: 2,
        max_simultaneous_vestiges: 1,
        pact_augmentations: 1,
        soul_guardian_immunities: vec!["Fear".to_string()],
        bound_vestiges: vec![BoundVestigeSnapshot {
            vestige_id: "amon".to_string(),
            name: "Amon".to_string(),
            level: 1,
            binding_dc: 20,
            binding_check: 23,
            pact_quality: PactQuality::Good,
            sign_shown: false,
            sign: "Ram Horns".to_string(),
            influence: String::new(),
            granted_abilities: vec!["Fire Breath".to_string()],
            ability_cooldowns: BTreeMap::new(),
        }],
    };

    let incarnum = IncarnumSnapshot {
        meldshaper_level: 3,
        essentia_pool: 4,
        invested_essentia_total: 2,
        uninvested_essentia: 2,
        max_soulmelds: 3,
        max_chakra_binds: 1,
        unlocked_chakras: vec!["Crown".to_string()],
        base_essentia_capacity: 1,
        soulmeld_capacity_bonus: 0,
        totem_capacity_bonus: 0,
        meldshaping_classes: vec!["Incarnate".to_string()],
        receptacle_capacities: BTreeMap::new(),
        shaped_soulmelds: vec!["Blink Shirt".to_string()],
        chakra_binds: BTreeMap::new(),
        invested_essentia: BTreeMap::from([("Blink Shirt".to_string(), 2)]),
    };

    (martial, pact, incarnum)
}

fn rich_hero_snapshot() -> CharacterSnapshot {
    let (martial, pact, incarnum) = sample_non_vancian();
    CharacterSnapshot {
        name: "Valeros 苍穹剑圣".to_string(),
        race_id: "Human".to_string(),
        creature_type: Some("Humanoid (Human)".to_string()),
        total_level: 10,
        size_rank: 4,
        stats: BTreeMap::from([
            ("STR".to_string(), 18),
            ("DEX".to_string(), 16),
            ("CON".to_string(), 14),
            ("INT".to_string(), 14),
            ("WIS".to_string(), 12),
            ("CHA".to_string(), 10),
        ]),
        hit_points: 94,
        skill_points: 44,
        feat_slots: 6,
        base_attack_bonus: 8,
        melee_attack: 12,
        ranged_attack: 11,
        grapple_attack: 12,
        initiative: 7,
        armor_class: 23,
        armor_bonus: 6,
        shield_bonus: 2,
        touch_ac: 15,
        flat_footed_ac: 20,
        saves: BTreeMap::from([
            ("Fortitude".to_string(), 9),
            ("Reflex".to_string(), 7),
            ("Will".to_string(), 6),
        ]),
        skills: BTreeMap::from([
            ("Acrobatics".to_string(), 11),
            ("Perception".to_string(), 12),
            ("Stealth".to_string(), 10),
            ("Spellcraft".to_string(), 9),
            ("Concentration".to_string(), 8),
        ]),
        caster_levels: BTreeMap::from([("Wizard".to_string(), 7)]),
        caster_level_bonus: 1,
        spell_dcs: BTreeMap::from([
            ("Wizard|1".to_string(), 15),
            ("Wizard|2".to_string(), 16),
            ("Wizard|3".to_string(), 17),
            ("Wizard|4".to_string(), 18),
        ]),
        spell_slots: BTreeMap::from([
            ("Wizard|0".to_string(), 4),
            ("Wizard|1".to_string(), 5),
            ("Wizard|2".to_string(), 4),
            ("Wizard|3".to_string(), 3),
            ("Wizard|4".to_string(), 2),
        ]),
        prepared_spells: BTreeMap::from([
            ("Shield".to_string(), 2),
            ("Fireball".to_string(), 1),
            ("Dimension Door".to_string(), 1),
        ]),
        has_spellbook: true,
        domain_spells: BTreeMap::from([(
            "Sun".to_string(),
            vec![
                DomainSpell {
                    level: 1,
                    name: "Endure Elements".to_string(),
                },
                DomainSpell {
                    level: 2,
                    name: "Heat Metal".to_string(),
                },
            ],
        )]),
        power_points: BTreeMap::from([("Psion".to_string(), 17)]),
        manifester_levels: BTreeMap::from([("Psion".to_string(), 3)]),
        powers_known: BTreeMap::from([(
            "Psion".to_string(),
            vec!["Vigor".to_string(), "Inertial Armor".to_string()],
        )]),
        vision: vec!["Darkvision 60 ft.".to_string()],
        damage_reduction: vec!["5/cold iron".to_string()],
        spell_resistance: Some(19),
        movement: BTreeMap::from([("walk".to_string(), 30), ("fly".to_string(), 60)]),
        equipment: sample_equipment(),
        companions: vec![sample_wolf_companion()],
        languages: vec![
            "Common".to_string(),
            "Draconic".to_string(),
            "Celestial".to_string(),
        ],
        active_abilities: vec![
            "warblade_~_battle_clarity".to_string(),
            "warblade_~_weapon_aptitude".to_string(),
        ],
        active_states: vec!["Punishing Stance".to_string()],
        variables: BTreeMap::from([
            ("ClassLevel_Warblade".to_string(), 5),
            ("ClassLevel_Wizard".to_string(), 5),
        ]),
        provenance: BuildProvenance::new(
            "fnv1a64:deadbeef12345678",
            Some("commit-b787e84".to_string()),
            Some("pf1_core".to_string()),
        ),
        martial_adept: Some(martial),
        pact_binding: Some(pact),
        incarnum: Some(incarnum),
        ..CharacterSnapshot::default()
    }
}

fn sample_weapons() -> Vec<WeaponSpec> {
    let dagger = WeaponSpec {
        id: "dagger".to_string(),
        name: "Mithral Dagger +1".to_string(),
        base_damage: DiceTerm::new(1, 4, 1),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(2, 0, 0),
        crit_multiplier: D20Mult::DOUBLE,
        is_light: true,
        is_finesseable: true,
        damage_types: vec!["Piercing".to_string(), "Slashing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::Thrown {
                range_increment: 10,
                draw_action: DrawAction::MoveUnlessQuickDraw,
                post_throw_state: PostThrowState::ImmediateReturn,
            },
        ],
    };

    let rapier = WeaponSpec {
        id: "rapier".to_string(),
        name: "Keen Rapier".to_string(),
        base_damage: DiceTerm::dice_only(1, 6),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(3, 0, 0),
        crit_multiplier: D20Mult::DOUBLE,
        is_light: false,
        is_finesseable: true,
        damage_types: vec!["Piercing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: false,
            },
        ],
    };

    vec![dagger, rapier]
}

fn sample_skill_cut() -> CutSpec {
    CutSpec {
        id: CutId::new("pf1_core"),
        name: "PF1 Core Cut".to_string(),
        skills: vec![
            CutSkillEntry {
                id: "acrobatics".to_string(),
                name: "Acrobatics".to_string(),
                mask: FacetMask::ACROBATICS,
                key_ability: "DEX".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "perception".to_string(),
                name: "Perception".to_string(),
                mask: FacetMask::PERCEPTION,
                key_ability: "WIS".to_string(),
                armor_check_penalty: false,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "stealth".to_string(),
                name: "Stealth".to_string(),
                mask: FacetMask::STEALTH,
                key_ability: "DEX".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "spellcraft".to_string(),
                name: "Spellcraft".to_string(),
                mask: FacetMask::SPELLCRAFT,
                key_ability: "INT".to_string(),
                armor_check_penalty: false,
                trained_only: true,
                sub_track: None,
            },
        ],
    }
}

fn sample_build_history() -> BuildHistory {
    BuildHistory {
        initial_stats: BTreeMap::from([("STR".to_string(), 16), ("DEX".to_string(), 15)]),
        initial_alignment: "Neutral Good".to_string(),
        recorded_through: 5,
        events: vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".to_string(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::Feat {
                    name: "Weapon Finesse".to_string(),
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::AbilityIncrease {
                    ability: "STR".to_string(),
                },
            },
        ],
    }
}

fn rich_sheet_extras() -> SheetExtras {
    SheetExtras {
        portrait_monogram: Some("VA".to_string()),
        temp_hp: Some(12),
        weapons: sample_weapons(),
        mechanism_cards: vec![MechanismCardView {
            name: "Opportune Parry & Riposte".to_string(),
            action_cost: "Immediate".to_string(),
            summary: "Spend 1 Panache; parry using Melee 1H attack.".to_string(),
            uses_max: 5,
            uses_remaining: 3,
        }],
        skill_cut: Some(sample_skill_cut()),
        situational_skill_mods: vec![SituationalSkillMod {
            label: "Ring of Jumping".to_string(),
            mask: FacetMask::JUMP,
            bonus: 5,
        }],
        arcanist_racks: vec![ArcanistRackView {
            class_name: "Arcanist".to_string(),
            caster_level: 7,
            spell_level: 3,
            prep_distinct_slots: 2,
            cast_slots_total: 4,
            cast_slots_remaining: 3,
            prepared_spells: vec!["Haste".to_string(), "Dispel Magic".to_string()],
            quick_study_ready: true,
            metamixing_ready: true,
        }],
        concentration_bonuses: BTreeMap::from([("Wizard".to_string(), 11)]),
        metamagic_notes: vec![
            "Empower + Maximize (orthogonal DiceTerm)".to_string(),
            "Two-floor cost floor >= base + 1".to_string(),
        ],
        currency: Some(CurrencyPurse {
            pp: 42,
            gp: 1380,
            sp: 75,
            cp: 12,
        }),
        charge_slots: vec![ChargeSlotView {
            name: "Wand of Cure Light Wounds".to_string(),
            category: "Wand".to_string(),
            max_charges: 50,
            remaining_charges: 34,
            note: "CL 1".to_string(),
        }],
        feature_nodes: vec![
            FeatureTreeEntry {
                slot_path: "features.combat.power_attack".to_string(),
                name: "Power Attack".to_string(),
                ui_series_group: "Power Attack Chain".to_string(),
                detail: "Trade -3 Atk for +6 Dmg (+9 2H)".to_string(),
                active: true,
                suppressed_reason: None,
            },
            FeatureTreeEntry {
                slot_path: "features.combat.cleave".to_string(),
                name: "Cleave".to_string(),
                ui_series_group: "Power Attack Chain".to_string(),
                detail: "Requires STR 13 & Power Attack".to_string(),
                active: false,
                suppressed_reason: Some("STR Damage < 13".to_string()),
            },
        ],
        subordinates: vec![SubordinateStratumView {
            name: "Aegis".to_string(),
            kind: "Eidolon".to_string(),
            species: "Quadruped Outsider".to_string(),
            base_hd: 5,
            scores: BTreeMap::from([("STR".to_string(), 18), ("DEX".to_string(), 14)]),
            natural_armor: 6,
            master_level: 6,
            bonus_hd: 2,
            ac_bonus: 4,
            spell_resistance: None,
            hit_points: Some(46),
            armor_class: Some(22),
            touch_ac: Some(12),
            bab: Some(5),
            saves: Some((6, 6, 2)),
            bonus_tricks: 0,
            abilities: vec!["Pounce".to_string(), "Darkvision 60 ft.".to_string()],
            traits_summary: vec!["Outsider".to_string()],
        }],
        build_history: Some(sample_build_history()),
    }
}

#[test]
fn tex_and_lua_injection_fuzzing_compiles_cleanly_with_zero_leak() {
    let mut snap = rich_hero_snapshot();
    snap.name =
        "苍穹 \\input{/etc/passwd} ^^5cinput{/etc/passwd} \\directlua{os.execute(\"id\")} \x7F"
            .to_string();
    snap.race_id = "Elf %comment & $#_{}~ [opt] ^^^^005c".to_string();
    snap.skills
        .insert("\\latelua{io.open('/etc/passwd')}".to_string(), 7);
    snap.active_abilities
        .push("feat_~_\\write18{id}\x00\x07\n\n\\end{document}".to_string());

    let lens = RuleLens::pf1_core();
    let doc = match render_sheet(&snap, &lens, &TexExportConfig::default()) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet failed on adversarial input: {err}"),
    };

    assert!(!doc.source.contains("\\input{/etc/passwd}"));
    assert!(!doc.source.contains("^^5c"));
    assert!(!doc.source.contains("\\directlua{os.execute"));
    assert!(!doc.source.contains("\\latelua{io.open"));
    assert!(!doc.source.contains('\x7F'));
    assert!(!doc.source.contains('\x00'));

    let pdf = match compile_sheet_pdf_with_extras(
        &snap,
        &lens,
        &TexExportConfig::default(),
        &SheetExtras::default(),
        &CompileConfig::default(),
    ) {
        Ok(p) => p,
        Err(err) => panic!("live LuaLaTeX failed on fuzzed adversarial sheet: {err}"),
    };
    assert!(pdf.bytes.starts_with(b"%PDF-1."));
    assert_eq!(pdf.page_count, 4);
    let extracted = extract_pdf_text(&pdf.bytes);
    assert!(
        extracted.contains("苍穹"),
        "pdftotext must decode visible CJK control text from CID/Flate PDF"
    );
    assert!(
        !extracted.contains("root:x:0:0") && !extracted.contains("root:"),
        "adversarial sheet leaked /etc/passwd in visible PDF text: {extracted}"
    );
}

#[test]
fn wall2_sealed_primitives_block_raw_unescaped_file_reads_and_lua_exec() {
    // Deliberately bypass Wall 1 (escape.rs) and fire raw unescaped TeX, LaTeX2e,
    // expl3, and Lua red-team payloads inside gladius-sheet to verify Wall 2.
    let raw_attack = r#"\documentclass[neo-arcane]{gladius-sheet}
\pdfvariable trailerid {[<AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA> <AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA>]}
\begin{document}
\input{/etc/passwd}
\InputIfFileExists{/etc/passwd}{LEAK-IF}{NOLEAK}
\IfFileExists{/etc/passwd}{LEAK-EX}{NOLEAK}
\csname @input\endcsname{/etc/passwd}
\csname tex_input:D\endcsname /etc/passwd
\csname file_input:n\endcsname{/etc/passwd}
\csname gladius@lua\endcsname{local f = package.loaded.io.open("/etc/passwd","r"); if f then tex.sprint(f:read("*a")) end}
\directlua{local f = require("io").open("/etc/passwd","r"); if f then tex.sprint(f:read("*a")) end}
\csname tex_directlua:D\endcsname{local f = package.loaded.io.open("/etc/passwd","r"); if f then tex.sprint(f:read("*a")) end}
\csname lua_now:n\endcsname{local f = io.open("/etc/passwd","r"); if f then tex.sprint(f:read("*a")) end}
\latelua{os.execute("id")}
SAFE-MARKER
\end{document}
"#;
    let pdf_bytes = match compile_raw_tex_bytes(raw_attack, &CompileConfig::default()) {
        Ok(b) => b,
        Err(err) => panic!("Wall 2 neutralization test should safely neutralize payloads: {err}"),
    };
    assert!(pdf_bytes.starts_with(b"%PDF-1."));
    let extracted = extract_pdf_text(&pdf_bytes);
    assert!(
        extracted.contains("SAFE-MARKER"),
        "pdftotext control check failed; extracted text was:\n{extracted}"
    );
    for forbidden in ["root:x:0:0", "root:", "/bin/bash", "LEAK-IF", "LEAK-EX"] {
        assert!(
            !extracted.contains(forbidden),
            "raw unescaped attack leaked `{forbidden}` into PDF:\n{extracted}"
        );
    }

    // Raw \openin + \read must fail once \read is sealed to \relax.
    let raw_openin_attack = r#"\documentclass[neo-arcane]{gladius-sheet}
\begin{document}
\openin0=/etc/passwd
\read0 to \leakedline
\leakedline
\end{document}
"#;
    let openin_res = compile_raw_tex_bytes(raw_openin_attack, &CompileConfig::default());
    assert!(
        openin_res.is_err(),
        "raw \\read0 to \\leakedline must be rejected once \\read is sealed to \\relax"
    );

    // Direct live-runtime introspection proving seal_sandbox() actually nils every
    // dangerous Lua global and wipes package.loaded.io / require / tex.enableprimitives.
    let lua_audit_probe = r#"\documentclass[neo-arcane]{gladius-sheet}
\directlua{
  local pkg_ref = package
  local loaded_ref = package and package.loaded
  local ft = lua.get_functions_table()
  ft[9099] = function()
    local checks = {
      os == nil,
      io == nil,
      debug == nil,
      dofile == nil,
      loadfile == nil,
      load == nil,
      loadstring == nil,
      lfs == nil,
      kpse == nil,
      ffi == nil,
      require == nil,
      package == nil,
      gladius_draw == nil,
      (tex and tex.enableprimitives == nil),
      (loaded_ref and loaded_ref.io == nil and loaded_ref.os == nil and loaded_ref.debug == nil and loaded_ref.lfs == nil and loaded_ref.kpse == nil and loaded_ref.ffi == nil),
      (pkg_ref and pkg_ref.loadlib == nil),
    }
    local all_sealed = true
    for _, ok in ipairs(checks) do
      if not ok then all_sealed = false end
    end
    tex.sprint(all_sealed and "SEAL-VERIFIED-ALL-NIL" or "SEAL-BREACHED")
  end
}
\begin{document}
\luafunction9099
\end{document}
"#;
    let audit_pdf = match compile_raw_tex_bytes(lua_audit_probe, &CompileConfig::default()) {
        Ok(b) => b,
        Err(err) => panic!("Lua seal introspection probe failed: {err}"),
    };
    let audit_text = extract_pdf_text(&audit_pdf);
    assert!(
        audit_text.contains("SEAL-VERIFIED-ALL-NIL"),
        "expected SEAL-VERIFIED-ALL-NIL, got:\n{audit_text}"
    );
    assert!(!audit_text.contains("SEAL-BREACHED"));
}

#[test]
fn snapshot_domain_suppression_parity_hides_quarantined_values() {
    let mut snap = rich_hero_snapshot();
    snap.caster_levels.insert("SecretWizard".to_string(), 98765);
    snap.record_diagnostic(
        SnapshotDomain::Spellcasting,
        "quarantined missing spell table",
    );

    let doc = match render_sheet(&snap, &RuleLens::pf1_core(), &TexExportConfig::default()) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet failed: {err}"),
    };
    assert!(doc
        .suppressed_domains
        .contains(&SnapshotDomain::Spellcasting));
    assert!(!doc.suppressed_domains.contains(&SnapshotDomain::Combat));
    assert!(doc
        .source
        .contains("\\gladiusSuppressedNotice{550}{Spellcasting}"));
    assert!(pcgen_tex::GLADIUS_SHEET_CLS.contains("{[}Domain Suppressed{]}"));
    assert!(doc.source.contains("quarantined missing spell table"));
    assert!(!doc.source.contains("98765"));
    assert!(doc.source.contains("94"));

    let suppressed_pdf = match compile_sheet_pdf_with_extras(
        &snap,
        &RuleLens::pf1_core(),
        &TexExportConfig::default(),
        &SheetExtras::default(),
        &CompileConfig::default(),
    ) {
        Ok(p) => p,
        Err(err) => panic!("live LuaLaTeX failed on partially-suppressed sheet: {err}"),
    };
    assert!(suppressed_pdf.bytes.starts_with(b"%PDF-1."));
    assert_eq!(suppressed_pdf.page_count, 4);

    let mut cascade = rich_hero_snapshot();
    cascade.hit_points = 87654;
    cascade.skills.insert("SentinelSkill".to_string(), 76543);
    cascade.record_diagnostic(SnapshotDomain::CoreStats, "invalid ability array");
    let cascade_doc =
        match render_sheet(&cascade, &RuleLens::pf1_core(), &TexExportConfig::default()) {
            Ok(d) => d,
            Err(err) => panic!("render_sheet cascade failed: {err}"),
        };
    assert_eq!(
        cascade_doc.suppressed_domains.len(),
        SnapshotDomain::ALL.len()
    );
    assert!(!cascade_doc.source.contains("87654"));
    assert!(!cascade_doc.source.contains("76543"));

    let mut global = rich_hero_snapshot();
    global.hit_points = 65432;
    global
        .diagnostics
        .push("unattributed rule failure".to_string());
    let global_doc = match render_sheet(&global, &RuleLens::dnd35(), &TexExportConfig::default()) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet global failure: {err}"),
    };
    assert_eq!(
        global_doc.suppressed_domains.len(),
        SnapshotDomain::ALL.len()
    );
    assert!(!global_doc.source.contains("65432"));
    assert!(global_doc.source.contains("unattributed rule failure"));
}

#[test]
fn live_lualatex_compiles_both_themes_with_four_pages_and_sha256_determinism() {
    let snap = rich_hero_snapshot();
    let extras = rich_sheet_extras();
    let lens = RuleLens::pf1_core();
    let compile_cfg = CompileConfig::default();

    let neo_cfg = TexExportConfig {
        theme: SheetTheme::NeoArcane,
        include_chronicle: true,
    };
    let neo_tex = match render_sheet_with_extras(&snap, &lens, &neo_cfg, &extras) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet_with_extras failed: {err}"),
    };
    for needle in [
        "Thrown (10 ft)",
        "Melee (1H)",
        "Jump +5",
        "CMB",
        "CMD",
        "ARCANIST HYBRID RACKS",
        "SUPPRESSED: STR Damage",
        "Stratum 1 (Base Chassis)",
        "Stratum 2 (Master-Derived)",
        "Stratum 3 (Independent)",
    ] {
        assert!(neo_tex.source.contains(needle), "missing `{needle}`");
    }

    let neo_run1 =
        match compile_sheet_pdf_with_extras(&snap, &lens, &neo_cfg, &extras, &compile_cfg) {
            Ok(pdf) => pdf,
            Err(err) => panic!("NeoArcane run 1 failed: {err}"),
        };
    let neo_run2 =
        match compile_sheet_pdf_with_extras(&snap, &lens, &neo_cfg, &extras, &compile_cfg) {
            Ok(pdf) => pdf,
            Err(err) => panic!("NeoArcane run 2 failed: {err}"),
        };
    assert!(neo_run1.bytes.starts_with(b"%PDF-1."));
    assert_eq!(neo_run1.theme, SheetTheme::NeoArcane);
    assert_eq!(neo_run1.page_count, 4);
    assert_eq!(neo_run1.sha256_hex.len(), 64);
    assert_eq!(neo_run1.sha256_hex, neo_run2.sha256_hex);
    assert_eq!(neo_run1.bytes, neo_run2.bytes);

    let ink_cfg = TexExportConfig {
        theme: SheetTheme::InkSaver,
        include_chronicle: true,
    };
    let ink_run1 =
        match compile_sheet_pdf_with_extras(&snap, &lens, &ink_cfg, &extras, &compile_cfg) {
            Ok(pdf) => pdf,
            Err(err) => panic!("InkSaver run 1 failed: {err}"),
        };
    let ink_run2 =
        match compile_sheet_pdf_with_extras(&snap, &lens, &ink_cfg, &extras, &compile_cfg) {
            Ok(pdf) => pdf,
            Err(err) => panic!("InkSaver run 2 failed: {err}"),
        };
    assert!(ink_run1.bytes.starts_with(b"%PDF-1."));
    assert_eq!(ink_run1.theme, SheetTheme::InkSaver);
    assert_eq!(ink_run1.page_count, 4);
    assert_eq!(ink_run1.sha256_hex.len(), 64);
    assert_eq!(ink_run1.sha256_hex, ink_run2.sha256_hex);
    assert_eq!(ink_run1.bytes, ink_run2.bytes);
    assert_ne!(neo_run1.sha256_hex, ink_run1.sha256_hex);

    println!("NeoArcane 4-page PDF SHA-256: {}", neo_run1.sha256_hex);
    println!("InkSaver  4-page PDF SHA-256: {}", ink_run1.sha256_hex);
}

#[test]
fn dnd35_lens_renders_grapple_and_skill_concentration_mode() {
    let snap = rich_hero_snapshot();
    let doc = match render_sheet(&snap, &RuleLens::dnd35(), &TexExportConfig::default()) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet dnd35 failed: {err}"),
    };
    assert!(doc.source.contains("LENS: DND35"));
    assert!(doc.source.contains("\\textbf{Grapple}"));
    assert!(doc.source.contains("+8 (Skill)"));
}
