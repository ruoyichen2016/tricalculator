//! End-to-end integration tests for `pcgen-tex`:
//! - TeX/Lua injection fuzzing & Wall 2 raw unescaped primitive-seal verification
//! - `SnapshotDomain` suppression parity (isolated, CoreStats cascade, unattributed)
//! - Live `/usr/bin/lualatex` 4-page compilation for BOTH `NeoArcane` and `InkSaver`
//! - Consecutive-run SHA-256 byte determinism proof

use pcgen_core::abstract_values::{
    BabGrade, ContainerKind, CritProfile, D20Mult, DiceTerm, SaveGrade,
};
use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
use pcgen_core::character::DraftSpell;
use pcgen_core::class_play::{PactQuality, TriggerItem, TriggerKind, TriggerPower};
use pcgen_core::coords::{AuraSourceKey, ChannelId, CutId, LensId, SlotPath};
use pcgen_core::domain::{ClassDefinition, ClassProgression, RaceDefinition};
use pcgen_core::druid::AnimalCompanionStatistics;
use pcgen_core::encounter_ledger::{
    AcquireLeaseRequest, ActiveAuraState, ActorConditionState, ApplyMarkRequest, EncounterLedger,
    StartClockRequest, TempHpEntry,
};
use pcgen_core::equipment::EquipSlot;
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask};
use pcgen_core::magic_track::{MagicPowerSource, MagicTrackIR, MagicTrackSpec, PrepModel};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ChannelDelta, MechanismId, PoolId, PoolResetCadence,
};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::slot_algebra::{
    ChassisSpec, FeatureGrant, SaveGrades, SlotNode, SlotPayload, SlotTree, StandingGuard,
};
use pcgen_core::subordinates::SubordinateEntity;
use pcgen_core::weapon_modes::{
    CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
};
use pcgen_core::{BuildProvenance, CompiledRulePack, DomainSpell, EquipmentDefinition};
use pcgen_engine_core::{
    BoundVestigeSnapshot, CharacterDraft, CharacterSnapshot, CompanionSnapshot, Engine,
    IncarnumSnapshot, MartialAdeptSnapshot, MartialTrackSnapshot, PactBindingSnapshot,
    SnapshotDomain,
};
use pcgen_tex::{
    build_sheet_extras, compile_raw_tex_bytes, compile_sheet_pdf_with_extras, render_sheet,
    render_sheet_with_extras, ArcanistRackView, ChargeSlotView, CompileConfig, CurrencyPurse,
    FeatureTreeEntry, MechanismCardView, SecureTempDir, SheetExtras, SheetTheme,
    SituationalSkillMod, SubordinateStratumView, TexExportConfig,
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
        ..SheetExtras::default()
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

fn live_arcanist_pack() -> CompiledRulePack {
    let mut pack = CompiledRulePack::default();
    let pf1_lens = RuleLens::pf1_core();
    let cut = sample_skill_cut();
    pack.rule_lenses
        .insert(pf1_lens.id.clone(), pf1_lens.clone());
    pack.skill_cuts.insert(cut.id.clone(), cut);
    pack.default_lens_id = Some(pf1_lens.id.clone());

    let mut human = RaceDefinition::new("Human", "Human");
    human.size = "M".to_string();
    human.speed_feet = 30;
    pack.races.insert("Human".to_string(), human);

    let mut arcanist = ClassDefinition::new("Arcanist", "Arcanist");
    arcanist.hit_die = "6".to_string();
    arcanist.skill_points_per_level = 2;
    arcanist.spellcasting_ability = Some("INT".to_string());
    pack.classes.insert("Arcanist".to_string(), arcanist);
    pack.progressions.insert(
        "Arcanist".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 1, 2, 2],
            fortitude: vec![0, 0, 1, 1, 1],
            reflex: vec![0, 0, 1, 1, 1],
            will: vec![2, 3, 3, 4, 4],
            skill_points_per_level: 2,
            first_level_skill_points: 2,
            hit_die: "6".to_string(),
            skill_multiplier: 1,
            levels_per_feat: 0,
            add_levels: BTreeMap::new(),
            excluded_class: None,
            exchange_level: None,
            ..ClassProgression::default()
        },
    );

    let magic_spec = MagicTrackSpec::new(
        "Arcanist",
        MagicPowerSource::Arcane,
        PrepModel::ArcanistHybrid {
            prep_distinct_slots: BTreeMap::from([(1, 3), (2, 2)]),
            cast_slots: BTreeMap::from([(1, 4), (2, 3)]),
        },
        "INT",
        "wizard",
        9,
    );
    let mut magic_ir =
        MagicTrackIR::from_spec(SlotPath::new("features.arcanist.magic"), &magic_spec);
    magic_ir.supports_quick_study = true;
    magic_ir.supports_metamixing = true;
    pack.magic_tracks.insert("Arcanist".to_string(), magic_ir);

    let chassis = ChassisSpec::new(
        ContainerKind::BaseClass,
        6,
        BabGrade::Poor,
        SaveGrades::new(SaveGrade::Poor, SaveGrade::Poor, SaveGrade::Good),
        2,
        FacetMask::SPELLCRAFT | FacetMask::KNOWLEDGE_ARCANA,
    );
    let mut tree = SlotTree::new("Arcanist", chassis);
    let container = SlotNode::new(
        "features.arcanist",
        1,
        SlotPayload::Container {
            attrs: BTreeMap::new(),
        },
    );
    if let Err(err) = tree.insert_node(container) {
        panic!("insert container node failed: {err}");
    }
    let reservoir = SlotNode::new(
        "features.arcanist.reservoir",
        1,
        SlotPayload::FeatureGrant(FeatureGrant::new("arcane_reservoir", "Arcane Reservoir")),
    )
    .with_ui_series_group("Arcanist Exploits");
    if let Err(err) = tree.insert_node(reservoir) {
        panic!("insert reservoir node failed: {err}");
    }
    let agile_casting = SlotNode::new(
        "features.arcanist.agile_casting",
        3,
        SlotPayload::FeatureGrant(FeatureGrant::new("agile_casting", "Agile Casting")),
    )
    .with_ui_series_group("Arcanist Exploits")
    .with_standing_guard(StandingGuard::MaxArmorCategory {
        max_category: "light".to_string(),
    });
    if let Err(err) = tree.insert_node(agile_casting) {
        panic!("insert agile_casting node failed: {err}");
    }
    pack.slot_trees.insert("Arcanist".to_string(), tree);

    let mut plate = EquipmentDefinition::new("Full Plate", "Full Plate");
    plate.cost_gp = 1500.0;
    plate.weight_lb = 50.0;
    plate.armor_bonus = 9;
    plate.max_dex_bonus = Some(1);
    plate.armor_check_penalty = -6;
    plate.slot = EquipSlot::Body;
    plate.location = Some("Equipped".to_string());
    plate.type_tags = vec!["Armor".to_string(), "Heavy".to_string()];
    pack.equipment.insert("Full Plate".to_string(), plate);

    let mut dagger = EquipmentDefinition::new("Dagger", "Dagger");
    dagger.cost_gp = 2.0;
    dagger.weight_lb = 1.0;
    dagger.damage = Some("1d4".to_string());
    dagger.crit_range = Some(2);
    dagger.crit_mult = Some("x2".to_string());
    dagger.slot = EquipSlot::Weapon;
    dagger.location = Some("Equipped".to_string());
    dagger.type_tags = vec![
        "Weapon".to_string(),
        "Melee".to_string(),
        "Thrown".to_string(),
        "Light".to_string(),
    ];
    pack.equipment.insert("Dagger".to_string(), dagger);

    let mut gold_pouch = EquipmentDefinition::new("Gold Coin Pouch", "Gold Coin Pouch");
    gold_pouch.cost_gp = 250.0;
    gold_pouch.weight_lb = 5.0;
    gold_pouch.type_tags = vec!["Coin".to_string()];
    pack.equipment
        .insert("Gold Coin Pouch".to_string(), gold_pouch);
    pack
}

fn live_arcanist_ledger(actor: &ActorId) -> EncounterLedger {
    let mut ledger = EncounterLedger::new();
    ledger.register_pool(
        actor.clone(),
        PoolId::new("arcane_reservoir"),
        8,
        PoolResetCadence::Daily,
    );
    if let Err(err) = ledger.spend_pool(actor, &PoolId::new("arcane_reservoir"), 3, false) {
        panic!("spend_pool failed: {err}");
    }
    if let Err(err) = ledger.start_clock(StartClockRequest {
        actor: actor.clone(),
        clock_id: "inspire_courage".to_string(),
        mechanism_id: MechanismId::new("bardic_inspire_courage"),
        display_name: "Inspire Courage".to_string(),
        concurrency: None,
        max_duration_rounds: Some(5),
        linger_rounds: 0,
        on_cease_conditions: Vec::new(),
        evict_ids: Vec::new(),
    }) {
        panic!("start_clock failed: {err}");
    }
    if let Err(err) = ledger.apply_relational_mark(ApplyMarkRequest {
        source: actor.clone(),
        kind: "smite_mark".to_string(),
        target: ActorId::new("goblin_boss"),
        mechanism_id: MechanismId::new("smite_evil"),
        duration_rounds: Some(10),
        max_targets_per_source: 1,
        replace_oldest_on_exceed: true,
        bypass_dr: true,
        channel_deltas: vec![ChannelDelta::new(
            ChannelId::new("combat.attack"),
            "deflection",
            2,
        )],
        target_cooldown_hours: None,
    }) {
        panic!("apply_relational_mark failed: {err}");
    }
    if let Err(err) = ledger.acquire_timed_overlay(AcquireLeaseRequest {
        actor: actor.clone(),
        mechanism_id: MechanismId::new("martial_flexibility"),
        overlay_kind: "martial_flexibility".to_string(),
        concurrency: None,
        granted_choices: vec!["power_attack".to_string(), "cleave".to_string()],
        duration_rounds: 10,
        action_cost: ActionEconomyCost::Move,
        daily_lock_key: None,
        evict_ids: Vec::new(),
    }) {
        panic!("acquire_timed_overlay failed: {err}");
    }
    let aura_key = AuraSourceKey::new("skald:inspired_rage");
    ledger.set_active_aura(ActiveAuraState {
        source_key: aura_key.clone(),
        projector: ActorId::new("ally_skald"),
        mechanism_id: MechanismId::new("skald_inspired_rage"),
        label: "Inspired Rage".to_string(),
        radius_feet: 30,
        requires_consent: true,
        own_rage_override_allowed: true,
        active: true,
    });
    if let Err(err) = ledger.set_aura_consent(actor.clone(), aura_key, AuraConsent::AcceptExternal)
    {
        panic!("set_aura_consent failed: {err}");
    }
    let mut cond_state = ActorConditionState::default();
    cond_state.temp_hp_pools.insert(
        "false_life".to_string(),
        TempHpEntry {
            remaining: 9,
            expires_round: Some(20),
        },
    );
    ledger.conditions.insert(actor.clone(), cond_state);
    ledger
}

fn live_arcanist_engine_and_draft() -> (Engine, CharacterDraft) {
    let pack = live_arcanist_pack();
    let mut draft = CharacterDraft {
        id: "arcanist-01".to_string(),
        name: "Lyra Starbind".to_string(),
        race_id: "Human".to_string(),
        alignment: "Neutral Good".to_string(),
        active_lens_id: Some(LensId::new("pf1_core")),
        stats: BTreeMap::from([
            ("STR".to_string(), 10),
            ("DEX".to_string(), 14),
            ("CON".to_string(), 14),
            ("INT".to_string(), 18),
            ("WIS".to_string(), 12),
            ("CHA".to_string(), 14),
        ]),
        equipment: vec![
            "Full Plate".to_string(),
            "Dagger".to_string(),
            "Gold Coin Pouch".to_string(),
        ],
        choices: BTreeMap::from([
            ("currency_pp".to_string(), "15".to_string()),
            ("currency_sp".to_string(), "40".to_string()),
            ("currency_cp".to_string(), "8".to_string()),
        ]),
        preparations: vec![
            DraftSpell {
                name: "Magic Missile".to_string(),
                level: 1,
                class_id: Some("Arcanist".to_string()),
                times_memorized: 1,
                book: None,
            },
            DraftSpell {
                name: "Shield".to_string(),
                level: 1,
                class_id: Some("Arcanist".to_string()),
                times_memorized: 1,
                book: None,
            },
            DraftSpell {
                name: "Mirror Image".to_string(),
                level: 2,
                class_id: Some("Arcanist".to_string()),
                times_memorized: 1,
                book: None,
            },
        ],
        skills: BTreeMap::from([
            ("Acrobatics".to_string(), 4.0),
            ("Perception".to_string(), 5.0),
            ("Spellcraft".to_string(), 5.0),
        ]),
        subordinates: vec![SubordinateEntity::toad_familiar("fam_croak", "Croak")],
        build_history: Some(sample_build_history()),
        ..CharacterDraft::default()
    };
    for lvl in 1..=5 {
        draft.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Arcanist", lvl, 4, 0)],
        ));
    }
    draft
        .class_play
        .scene
        .resources
        .slots_spent
        .entry("Arcanist".to_string())
        .or_default()
        .insert(1, 1);
    draft.class_play.scene.resources.trigger_items.insert(
        "Wand of Cure Light Wounds".to_string(),
        TriggerItem {
            powers: BTreeMap::from([(
                "clw".to_string(),
                TriggerPower {
                    spell: "Cure Light Wounds".to_string(),
                    spell_list: "cleric".to_string(),
                    base_charges: 1,
                    heightened_level: None,
                },
            )]),
            kind: TriggerKind::Wand,
            caster_level: 1,
            casting_track: "Cleric".to_string(),
            charges: 32,
        },
    );
    draft.encounter_ledger = live_arcanist_ledger(&ActorId::new("arcanist-01"));
    (Engine::new(pack), draft)
}

fn assert_live_arcanist_extras(extras: &SheetExtras) {
    assert_eq!(extras.temp_hp, Some(9));
    assert!(
        !extras.weapons.is_empty(),
        "expected live multi-modal weapons from snapshot"
    );
    for expected_card in [
        "Arcane Reservoir",
        "Inspire Courage",
        "Smite Mark (goblin_boss)",
        "Martial Flexibility (Lease #1)",
        "Inspired Rage",
    ] {
        assert!(
            extras
                .mechanism_cards
                .iter()
                .any(|c| c.name == expected_card),
            "missing mechanism card `{expected_card}` in {:?}",
            extras.mechanism_cards
        );
    }
    assert_eq!(
        extras.skill_cut.as_ref().map(|c| c.id.as_str()),
        Some("pf1_core")
    );
    assert_eq!(extras.arcanist_racks.len(), 2);
    let lvl1_rack = &extras.arcanist_racks[0];
    assert_eq!(lvl1_rack.spell_level, 1);
    assert_eq!(lvl1_rack.prep_distinct_slots, 3);
    assert_eq!(lvl1_rack.cast_slots_total, 4);
    assert_eq!(lvl1_rack.cast_slots_remaining, 3);
    assert!(lvl1_rack.quick_study_ready);
    assert!(lvl1_rack.metamixing_ready);
    assert!(lvl1_rack
        .prepared_spells
        .contains(&"Magic Missile".to_string()));
    assert!(lvl1_rack.prepared_spells.contains(&"Shield".to_string()));
    assert!(extras
        .metamagic_notes
        .iter()
        .any(|n| n.contains("Metamixing")));
    assert!(extras
        .metamagic_notes
        .iter()
        .any(|n| n.contains("Quick Study")));
    assert_eq!(
        extras.currency,
        Some(CurrencyPurse {
            pp: 15,
            gp: 250,
            sp: 40,
            cp: 8,
        })
    );
    assert!(extras.charge_slots.iter().any(|c| {
        c.name == "Wand of Cure Light Wounds" && c.remaining_charges == 32 && c.max_charges == 50
    }));
    assert!(extras.charge_slots.iter().any(|c| {
        c.name == "Arcane Reservoir" && c.remaining_charges == 5 && c.max_charges == 8
    }));

    let active_node = match extras
        .feature_nodes
        .iter()
        .find(|n| n.name == "Arcane Reservoir")
    {
        Some(n) => n,
        None => panic!("missing Arcane Reservoir SlotTree node"),
    };
    assert_eq!(active_node.ui_series_group, "Arcanist Exploits");
    assert!(active_node.active);
    assert!(active_node.suppressed_reason.is_none());

    let suppressed_node = match extras
        .feature_nodes
        .iter()
        .find(|n| n.name == "Agile Casting")
    {
        Some(n) => n,
        None => panic!("missing Agile Casting SlotTree node"),
    };
    assert_eq!(suppressed_node.ui_series_group, "Arcanist Exploits");
    assert!(!suppressed_node.active);
    assert!(suppressed_node
        .suppressed_reason
        .as_deref()
        .is_some_and(|r| r.contains("Heavy")));

    let familiar = match extras.subordinates.iter().find(|s| s.name == "Croak") {
        Some(s) => s,
        None => panic!("missing 3-stratum Toad Familiar Croak"),
    };
    assert_eq!(familiar.kind, "Familiar");
    assert!(familiar.hit_points.is_some());
    assert!(familiar
        .abilities
        .iter()
        .any(|a| a.contains("Toad Familiar (+3 HP)")));
    assert!(extras.build_history.is_some());
}

#[test]
fn live_build_sheet_extras_populates_pages_one_through_four_and_compiles_deterministically() {
    let (engine, draft) = live_arcanist_engine_and_draft();
    let snapshot = engine.evaluate(&draft);
    assert!(
        snapshot.diagnostics.is_empty(),
        "unexpected snapshot diagnostics: {:?}",
        snapshot.diagnostics
    );
    let extras = build_sheet_extras(&engine, &draft, &snapshot);
    assert_live_arcanist_extras(&extras);

    // Render .tex and verify Pages 1-4 reflect live SheetExtras
    let export_cfg = TexExportConfig::default();
    let doc =
        match render_sheet_with_extras(&snapshot, &snapshot.active_rule_lens, &export_cfg, &extras)
        {
            Ok(d) => d,
            Err(err) => panic!("render_sheet_with_extras failed: {err}"),
        };
    for needle in [
        "Inspire Courage",
        "Smite Mark",
        "Martial Flexibility",
        "ARCANIST HYBRID RACKS",
        "Magic Missile",
        "Metamixing",
        "Wand of Cure Light",
        "(32/50)",
        "Arcanist Exploits",
        "Agile Casting",
        "SUPPRESSED:",
        "250",
        "Croak",
        "Stratum 1 (Base Chassis)",
        "Stratum 2 (Master-Derived)",
        "Stratum 3 (Independent)",
        "Power Attack",
    ] {
        assert!(
            doc.source.contains(needle),
            "live rendered .tex missing `{needle}`"
        );
    }

    // Compile twice consecutively with sandboxed /usr/bin/lualatex and verify byte-exact determinism
    let compile_cfg = CompileConfig::default();
    let pdf1 = match compile_sheet_pdf_with_extras(
        &snapshot,
        &snapshot.active_rule_lens,
        &export_cfg,
        &extras,
        &compile_cfg,
    ) {
        Ok(p) => p,
        Err(err) => panic!("live LuaLaTeX run 1 failed: {err}"),
    };
    let pdf2 = match compile_sheet_pdf_with_extras(
        &snapshot,
        &snapshot.active_rule_lens,
        &export_cfg,
        &extras,
        &compile_cfg,
    ) {
        Ok(p) => p,
        Err(err) => panic!("live LuaLaTeX run 2 failed: {err}"),
    };
    assert!(pdf1.bytes.starts_with(b"%PDF-1."));
    assert_eq!(pdf1.page_count, 4);
    assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
    assert_eq!(pdf1.bytes, pdf2.bytes);
}

#[test]
fn live_build_sheet_extras_respects_snapshot_domain_suppression_parity() {
    let (engine, draft) = live_arcanist_engine_and_draft();
    let mut snapshot = engine.evaluate(&draft);

    snapshot.record_diagnostic(SnapshotDomain::Combat, "combat quarantine");
    snapshot.record_diagnostic(SnapshotDomain::Skills, "skills quarantine");
    snapshot.record_diagnostic(SnapshotDomain::Spellcasting, "spellcasting quarantine");
    snapshot.record_diagnostic(SnapshotDomain::Companions, "companions quarantine");
    snapshot.record_diagnostic(SnapshotDomain::General, "general quarantine");

    let extras = build_sheet_extras(&engine, &draft, &snapshot);
    assert!(extras.temp_hp.is_none());
    assert!(extras.weapons.is_empty());
    assert!(extras.mechanism_cards.is_empty());
    assert!(extras.skill_cut.is_none());
    assert!(extras.situational_skill_mods.is_empty());
    assert!(extras.arcanist_racks.is_empty());
    assert!(extras.concentration_bonuses.is_empty());
    assert!(extras.metamagic_notes.is_empty());
    assert!(extras.currency.is_none());
    assert!(extras.charge_slots.is_empty());
    assert!(extras.feature_nodes.is_empty());
    assert!(extras.subordinates.is_empty());
    assert!(extras.build_history.is_none());
}

#[test]
fn creature_body_renders_species_arts_augmented_nonabilities_and_templates_with_4page_determinism()
{
    use pcgen_core::coords::SlotPath;
    use pcgen_core::creature_body::{
        resolve_creature_body, resolve_race_art_patches, AbilityRule, AlternateRacialTrait,
        HitDieTransform, RaceBranchAxis, RacialTraitSlot,
    };
    use pcgen_core::domain::{RaceDefinition, TemplateDefinition, TemplateKind};

    let mut race = RaceDefinition::new("Sun Elf", "Sun Elf");
    race.species_family = Some("Elf".to_string());
    race.branch_axis = RaceBranchAxis::Subrace;
    race.counts_as = vec!["Elf".to_string(), "Sun Elf".to_string()];
    race.racial_traits = vec![
        RacialTraitSlot {
            slot: SlotPath::new("traits.keen_senses"),
            name: "Keen Senses".to_string(),
            summary: "+2 Perception".to_string(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.elven_magic"),
            name: "Elven Magic".to_string(),
            summary: "+2 vs SR".to_string(),
            ui_series_group: None,
        },
    ];
    race.alternate_racial_traits = vec![AlternateRacialTrait {
        id: "envoy".to_string(),
        name: "Envoy".to_string(),
        replaces: vec![SlotPath::new("traits.elven_magic")],
        target_slot: None,
        summary: "1/day divination SLAs".to_string(),
    }];

    let mut half_dragon = TemplateDefinition::new("Half-Dragon (Red)", "Half-Dragon (Red)");
    half_dragon.kind = TemplateKind::Inherited;
    half_dragon.level_adjustment = Some(3);
    half_dragon.cr_adjustment = Some(2);
    half_dragon.type_rewrite = Some("Dragon".to_string());
    half_dragon.requires_living = true;

    let mut lich = TemplateDefinition::new("Lich", "Lich");
    lich.kind = TemplateKind::Acquired;
    lich.level_adjustment = Some(4);
    lich.cr_adjustment = Some(2);
    lich.type_rewrite = Some("Undead".to_string());
    lich.requires_living = true;
    lich.ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    lich.hit_die_transform = HitDieTransform::OverrideAll(12);

    let art_patches = match resolve_race_art_patches(&race, &["envoy".to_string()]) {
        Ok(p) => p,
        Err(err) => panic!("resolve_race_art_patches failed: {err}"),
    };
    let pf1_body = match resolve_creature_body(
        &race,
        &[&half_dragon],
        &[(&lich, 11)],
        &art_patches,
        &RuleLens::pf1_core(),
    ) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body failed: {err}"),
    };

    let mut snapshot = rich_hero_snapshot();
    snapshot.name = "Aelindra Lich".to_string();
    snapshot.race_id = "Sun Elf".to_string();
    snapshot.creature_type = Some("Undead".to_string());
    snapshot.active_rule_lens = RuleLens::pf1_core();
    snapshot.stats.insert("CON".to_string(), 0);
    snapshot.stats.insert("CHA".to_string(), 20);
    snapshot.creature_body = Some(pf1_body);

    let cfg = TexExportConfig::default();
    let doc = match render_sheet(&snapshot, &RuleLens::pf1_core(), &cfg) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet failed: {err}"),
    };

    // Page 1: CON medallion shows — / —, PF1 CHA-to-HP annotation, Species/Branch, Augmented type, ART, templates.
    assert!(
        doc.source.contains("\\gladiusSetAbility{iii}{CON}{—}{—}"),
        "expected nonability CON medallion in .tex:\n{}",
        doc.source
    );
    assert!(doc.source.contains("PF1 Lens: CHA to HP/Fort (CON —)"));
    assert!(doc.source.contains("Sun Elf (Elf · Subrace)"));
    assert!(doc.source.contains("Undead (Augmented Humanoid"));
    assert!(doc.source.contains("Envoy"));
    assert!(doc.source.contains("Inherited: Half-Dragon (Red)"));
    assert!(doc.source.contains("Acquired @L11: Lich"));

    // Page 4: Creature Body line and Template Timeline badges appear on Page 4 too.
    assert!(doc.source.contains("\\textbf{Creature Body:}"));
    assert!(doc.source.contains("\\textbf{Template Timeline:}"));

    // 4-page byte-exact SHA-256 determinism under 4-wall LuaLaTeX sandbox!
    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let compile_cfg = CompileConfig::default();
        let extras = SheetExtras::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &snapshot,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 1 failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &snapshot,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 2 failed: {err}"),
        };
        assert_eq!(pdf1.page_count, 4, "must preserve strict 4-page layout");
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert_eq!(pdf1.bytes, pdf2.bytes);
    }
}

#[test]
fn progression_ref_and_advanced_variant_render_page1_badges_with_4page_determinism() {
    use pcgen_core::creature_body::{resolve_creature_body, RaceBranchAxis};
    use pcgen_core::domain::{RaceDefinition, RacePlayability};
    use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};

    // 1. Parametric monster tier (True Dragon · Adult) renders Page 1 subtitle + badge deterministically.
    let mut dragon = RaceDefinition::new("Dragon (Black Adult)", "Black Dragon, Adult");
    dragon.species_family = Some("Dragon".to_string());
    dragon.branch_axis = RaceBranchAxis::MonsterAgeTier;
    dragon.playability = RacePlayability::NonPlayable;
    dragon.size = "L".to_string();
    dragon.racial_hd = 19;
    dragon.racial_hit_die = Some(12);
    dragon.traits.race_type = Some("Dragon".to_string());
    dragon.traits.subtypes = vec!["Water".to_string()];
    dragon.progression_ref = Some(MonsterProgressionRef {
        chassis: MonsterChassisKind::TrueDragon,
        species_id: "dragon_black".to_string(),
        tier_index: 5,
        tier_label: "Adult".to_string(),
    });
    let dragon_body = match resolve_creature_body(&dragon, &[], &[], &[], &RuleLens::dnd35()) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body dragon failed: {err}"),
    };
    let mut dragon_snap = rich_hero_snapshot();
    dragon_snap.name = "Vorgath".to_string();
    dragon_snap.race_id = "Dragon (Black Adult)".to_string();
    dragon_snap.creature_type = Some("Dragon".to_string());
    dragon_snap.active_rule_lens = RuleLens::dnd35();
    dragon_snap.creature_body = Some(dragon_body);

    let cfg = TexExportConfig::default();
    let dragon_doc = match render_sheet(&dragon_snap, &RuleLens::dnd35(), &cfg) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet dragon failed: {err}"),
    };
    assert!(
        dragon_doc
            .source
            .contains("Black Dragon, Adult (True Dragon · Adult)"),
        "expected Page 1 subtitle with True Dragon · Adult:\n{}",
        dragon_doc.source
    );
    assert!(
        dragon_doc
            .source
            .contains("\\textbf{Progression:} \\gladiusBadge{True Dragon · Adult}"),
        "expected Page 1 Progression badge:\n{}",
        dragon_doc.source
    );

    // 2. Singleton AdvancedVariant renders Advanced subtitle + badge on Page 1.
    let mut wraith = RaceDefinition::new("Dread Wraith", "Dread Wraith");
    wraith.species_family = Some("Wraith".to_string());
    wraith.branch_axis = RaceBranchAxis::AdvancedVariant;
    wraith.playability = RacePlayability::NonPlayable;
    wraith.size = "L".to_string();
    wraith.racial_hd = 16;
    wraith.traits.race_type = Some("Undead".to_string());
    let wraith_body = match resolve_creature_body(&wraith, &[], &[], &[], &RuleLens::dnd35()) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body wraith failed: {err}"),
    };
    let mut wraith_snap = rich_hero_snapshot();
    wraith_snap.name = "Umbra".to_string();
    wraith_snap.race_id = "Dread Wraith".to_string();
    wraith_snap.creature_type = Some("Undead".to_string());
    wraith_snap.active_rule_lens = RuleLens::dnd35();
    wraith_snap.creature_body = Some(wraith_body);

    let wraith_doc = match render_sheet(&wraith_snap, &RuleLens::dnd35(), &cfg) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet wraith failed: {err}"),
    };
    assert!(
        wraith_doc
            .source
            .contains("Dread Wraith (Wraith · Advanced)"),
        "expected Page 1 subtitle with Advanced label:\n{}",
        wraith_doc.source
    );
    assert!(
        wraith_doc
            .source
            .contains("\\textbf{Variant:} \\gladiusBadge{Advanced}"),
        "expected Page 1 Variant Advanced badge:\n{}",
        wraith_doc.source
    );

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let compile_cfg = CompileConfig::default();
        let extras = SheetExtras::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &dragon_snap,
            &RuleLens::dnd35(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 1 dragon failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &dragon_snap,
            &RuleLens::dnd35(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 2 dragon failed: {err}"),
        };
        assert_eq!(pdf1.page_count, 4, "must preserve strict 4-page layout");
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert_eq!(pdf1.bytes, pdf2.bytes);
    }
}

fn inspect_pdfinfo_page_count(pdf_bytes: &[u8]) -> Option<usize> {
    if !std::path::Path::new("/usr/bin/pdfinfo").is_file() {
        return None;
    }
    let dir = match SecureTempDir::create(None) {
        Ok(d) => d,
        Err(err) => panic!("failed to create temp dir for pdfinfo: {err}"),
    };
    let pdf_path = dir.path().join("inspect.pdf");
    if let Err(err) = fs::write(&pdf_path, pdf_bytes) {
        panic!("failed to write inspect.pdf: {err}");
    }
    let output = match Command::new("/usr/bin/pdfinfo").arg(&pdf_path).output() {
        Ok(o) => o,
        Err(err) => panic!("failed to invoke pdfinfo: {err}"),
    };
    assert!(
        output.status.success(),
        "pdfinfo failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("Pages:") {
            if let Ok(n) = rest.trim().parse::<usize>() {
                return Some(n);
            }
        }
    }
    None
}

fn verify_pdftoppm_renders_png(pdf_bytes: &[u8], expected_pages: usize) {
    if !std::path::Path::new("/usr/bin/pdftoppm").is_file() {
        return;
    }
    let dir = match SecureTempDir::create(None) {
        Ok(d) => d,
        Err(err) => panic!("failed to create temp dir for pdftoppm: {err}"),
    };
    let pdf_path = dir.path().join("render.pdf");
    if let Err(err) = fs::write(&pdf_path, pdf_bytes) {
        panic!("failed to write render.pdf: {err}");
    }
    let prefix = dir.path().join("page");
    let output = match Command::new("/usr/bin/pdftoppm")
        .arg("-png")
        .arg("-r")
        .arg("72")
        .arg(&pdf_path)
        .arg(&prefix)
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("failed to invoke pdftoppm: {err}"),
    };
    assert!(
        output.status.success(),
        "pdftoppm failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut png_count = 0usize;
    let entries = match fs::read_dir(dir.path()) {
        Ok(e) => e,
        Err(err) => panic!("read_dir failed: {err}"),
    };
    for entry in entries.flatten() {
        if entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext == "png")
        {
            let bytes = match fs::read(entry.path()) {
                Ok(b) => b,
                Err(err) => panic!("read rendered png failed: {err}"),
            };
            assert!(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "rendered PNG must carry valid PNG header"
            );
            png_count += 1;
        }
    }
    assert_eq!(
        png_count, expected_pages,
        "pdftoppm PNG count must match PDF page count"
    );
}

#[test]
fn qa_stress_l20_mystic_theurge_dual_caster_paginates_overflow_deterministically() {
    let mut snap = rich_hero_snapshot();
    snap.name = "Aurelia of the Twin Stars".to_string();
    snap.total_level = 20;
    snap.hit_points = 148;
    snap.base_attack_bonus = 10;
    snap.caster_levels = BTreeMap::from([("Wizard".to_string(), 17), ("Cleric".to_string(), 13)]);
    snap.spell_slots.clear();
    snap.spell_dcs.clear();
    snap.spell_access.clear();

    let mut wiz_spells = Vec::new();
    let mut clr_spells = Vec::new();
    for lvl in 0..=9u32 {
        snap.spell_slots.insert(format!("Wizard:{lvl}"), 5);
        snap.spell_dcs
            .insert(format!("Wizard:{lvl}"), 18 + lvl as i32);
        for idx in 1..=4u32 {
            let name = match (lvl, idx) {
                (9, 1) => "Wish".to_string(),
                (9, 2) => "Time Stop".to_string(),
                (9, 3) => "Meteor Swarm".to_string(),
                _ => format!("Arcane Sigil L{lvl}-{idx}"),
            };
            wiz_spells.push(pcgen_engine_core::magic::AccessibleSpell {
                spell: name,
                level: lvl,
                power: pcgen_core::SpellPowerType::Arcane,
                known: true,
                prohibited: false,
                source_list: "Wizard".to_string(),
            });
        }
    }
    for lvl in 0..=7u32 {
        snap.spell_slots.insert(format!("Cleric:{lvl}"), 4);
        snap.spell_dcs
            .insert(format!("Cleric:{lvl}"), 17 + lvl as i32);
        for idx in 1..=3u32 {
            let name = match (lvl, idx) {
                (7, 1) => "Resurrection".to_string(),
                (7, 2) => "Holy Word".to_string(),
                _ => format!("Divine Prayer L{lvl}-{idx}"),
            };
            clr_spells.push(pcgen_engine_core::magic::AccessibleSpell {
                spell: name,
                level: lvl,
                power: pcgen_core::SpellPowerType::Divine,
                known: true,
                prohibited: false,
                source_list: "Cleric".to_string(),
            });
        }
    }
    // 40 Wizard spells + 24 Cleric spells = 64 spells across 18 spell racks
    snap.spell_access.insert("Wizard".to_string(), wiz_spells);
    snap.spell_access.insert("Cleric".to_string(), clr_spells);
    snap.domain_spells.insert(
        "Magic".to_string(),
        vec![DomainSpell {
            level: 9,
            name: "Disjunction".to_string(),
        }],
    );

    let cfg = TexExportConfig::default();
    let extras = SheetExtras {
        metamagic_notes: vec![
            "Quicken Spell (+4)".to_string(),
            "Persistent Spell (+2)".to_string(),
        ],
        ..SheetExtras::default()
    };

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let compile_cfg = CompileConfig::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("Mystic Theurge compile 1 failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("Mystic Theurge compile 2 failed: {err}"),
        };
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert_eq!(pdf1.bytes, pdf2.bytes);
        assert!(
            pdf1.page_count >= 5,
            "64-spell dual-caster must trigger clean Appendix pagination (got {} pages)",
            pdf1.page_count
        );
        if let Some(info_pages) = inspect_pdfinfo_page_count(&pdf1.bytes) {
            assert_eq!(info_pages, pdf1.page_count);
        }
        let vbox_warnings: Vec<&String> = pdf1
            .log_warnings
            .iter()
            .filter(|w| w.contains("Overfull \\vbox"))
            .collect();
        assert!(
            vbox_warnings.is_empty(),
            "Mystic Theurge PDF must have zero Overfull \\vbox warnings: {vbox_warnings:?}"
        );
        let text = extract_pdf_text(&pdf1.bytes);
        assert!(text.contains("Overflow Continuation Appendix"));
        assert!(text.contains("Wish"));
        assert!(text.contains("Time Stop"));
        assert!(text.contains("Meteor Swarm"));
        assert!(text.contains("Resurrection"));
        assert!(text.contains("Holy Word"));
        verify_pdftoppm_renders_png(&pdf1.bytes, pdf1.page_count);
    }
}

#[test]
fn qa_stress_full_rack_arcanist_fcb_archetypes_and_wield_topology() {
    let mut snap = rich_hero_snapshot();
    snap.name = "Mireille the Arcanist".to_string();
    snap.total_level = 18;
    snap.active_rule_lens = RuleLens::pf1_core();
    snap.equipment = (1..=18)
        .map(|idx| {
            let mut item =
                EquipmentDefinition::new(format!("gear_{idx}"), format!("Arcane Relic #{idx}"));
            item.cost_gp = 500.0 * idx as f64;
            item.weight_lb = 1.5;
            item.slot = EquipSlot::None;
            item.location = Some("Pack".to_string());
            item
        })
        .collect();

    let arcanist_racks: Vec<ArcanistRackView> = (1..=9u32)
        .map(|lvl| ArcanistRackView {
            class_name: "Arcanist".to_string(),
            caster_level: 18,
            spell_level: lvl,
            prep_distinct_slots: 3,
            cast_slots_total: 4,
            cast_slots_remaining: 3,
            prepared_spells: vec![
                format!("Arcanist L{lvl} Primary"),
                format!("Arcanist L{lvl} Utility"),
            ],
            quick_study_ready: true,
            metamixing_ready: lvl <= 7,
        })
        .collect();

    let starknife = WeaponSpec {
        id: "starknife_1".to_string(),
        name: "Desnan Starknife +3".to_string(),
        base_damage: DiceTerm::dice_only(1, 4),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(1, 0, 0),
        crit_multiplier: D20Mult::new(3),
        is_light: true,
        is_finesseable: true,
        damage_types: vec!["Piercing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::Thrown {
                range_increment: 20,
                draw_action: DrawAction::MoveUnlessQuickDraw,
                post_throw_state: PostThrowState::ImmediateReturn,
            },
        ],
    };
    let staff = WeaponSpec {
        id: "quarterstaff_1".to_string(),
        name: "Staff of Force".to_string(),
        base_damage: DiceTerm::dice_only(1, 6),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(1, 0, 0),
        crit_multiplier: D20Mult::new(2),
        is_light: false,
        is_finesseable: false,
        damage_types: vec!["Bludgeoning".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: true,
            },
        ],
    };

    let feature_nodes: Vec<FeatureTreeEntry> = (1..=28)
        .map(|idx| FeatureTreeEntry {
            slot_path: format!("features.arcanist.exploit_{idx}"),
            name: format!("Arcane Exploit #{idx}"),
            ui_series_group: if idx <= 14 {
                "Arcanist Exploits".to_string()
            } else {
                "Metamagic & Bloodline".to_string()
            },
            detail: "Pool 1 pt".to_string(),
            active: idx % 7 != 0,
            suppressed_reason: (idx % 7 == 0).then(|| "Reservoir Depleted".to_string()),
        })
        .collect();

    let extras = SheetExtras {
        arcanist_racks,
        weapons: vec![starknife, staff],
        feature_nodes,
        fcb_progress: vec![
            pcgen_tex::FcbProgressView {
                class_family: "Arcanist".to_string(),
                option_id: "Exploit".to_string(),
                exact_fraction: "4/6".to_string(),
                granted: 0,
                progress_num: 4,
                progress_den: 6,
            },
            pcgen_tex::FcbProgressView {
                class_family: "Arcanist".to_string(),
                option_id: "Hp".to_string(),
                exact_fraction: "12".to_string(),
                granted: 12,
                progress_num: 1,
                progress_den: 1,
            },
        ],
        active_archetypes: vec![
            "Blood Arcanist (Arcanist)".to_string(),
            "School Savant (Arcanist)".to_string(),
        ],
        wield_topology_summary: Some(
            "Buckler Shared Hand (Shield AC Retained) · 2 multi-modal weapons".to_string(),
        ),
        ..SheetExtras::default()
    };

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let cfg = TexExportConfig::default();
        let compile_cfg = CompileConfig::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("Full-Rack Arcanist compile failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("Full-Rack Arcanist compile 2 failed: {err}"),
        };
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert!(pdf1.page_count >= 5);
        let vbox_warnings: Vec<&String> = pdf1
            .log_warnings
            .iter()
            .filter(|w| w.contains("Overfull \\vbox"))
            .collect();
        assert!(
            vbox_warnings.is_empty(),
            "Arcanist PDF must have zero Overfull \\vbox warnings: {vbox_warnings:?}"
        );
        let text = extract_pdf_text(&pdf1.bytes);
        assert!(text.contains("FAVORED CLASS BONUS PROGRESS"));
        assert!(text.contains("Blood Arcanist"));
        assert!(text.contains("School Savant"));
        assert!(text.contains("Buckler Shared Hand"));
        assert!(text.contains("Arcanist L9 Primary"));
        assert!(text.contains("Arcane Relic #18"));
        assert!(text.contains("Arcane Exploit #28"));
    }
}

#[test]
fn qa_stress_l15_skald_three_subordinates_and_aura_consent_cards() {
    let mut snap = rich_hero_snapshot();
    snap.name = "Torvald Ironvoice".to_string();
    snap.total_level = 15;
    snap.active_rule_lens = RuleLens::pf1_core();
    snap.companions.clear();

    let make_sub =
        |name: &str, kind: &str, species: &str, hd: u32, hp: i64| SubordinateStratumView {
            name: name.to_string(),
            kind: kind.to_string(),
            species: species.to_string(),
            base_hd: hd,
            scores: BTreeMap::from([
                ("STR".to_string(), 18),
                ("DEX".to_string(), 14),
                ("CON".to_string(), 16),
            ]),
            natural_armor: 6,
            master_level: 15,
            bonus_hd: 4,
            ac_bonus: 4,
            spell_resistance: Some(20),
            hit_points: Some(hp),
            armor_class: Some(26),
            touch_ac: Some(14),
            bab: Some(11),
            saves: Some((10, 9, 6)),
            bonus_tricks: 5,
            abilities: vec!["Share Spells".to_string(), "Evasion".to_string()],
            traits_summary: vec!["Scent".to_string(), "Darkvision 60 ft".to_string()],
        };

    let extras = SheetExtras {
        subordinates: vec![
            make_sub("Fenrir", "Animal Companion", "Dire Wolf", 12, 118),
            make_sub(
                "Astrid Shieldmaiden",
                "Leadership Cohort",
                "Human Fighter 13",
                13,
                134,
            ),
            make_sub("Muninn", "Arcane Familiar", "Raven", 15, 72),
        ],
        mechanism_cards: vec![
            MechanismCardView {
                name: "Inspired Rage".to_string(),
                action_cost: "Sustained".to_string(),
                summary: "Ally Consent: Astrid [Accept], Fenrir [Accept], Muninn [Decline]"
                    .to_string(),
                uses_max: 24,
                uses_remaining: 18,
            },
            MechanismCardView {
                name: "Spell Kenning".to_string(),
                action_cost: "Full-Round".to_string(),
                summary: "Cast any Bard, Cleric, or Wizard spell".to_string(),
                uses_max: 2,
                uses_remaining: 2,
            },
            MechanismCardView {
                name: "Dirge of Doom".to_string(),
                action_cost: "Standard".to_string(),
                summary: "Foes within 30 ft shaken".to_string(),
                uses_max: 0,
                uses_remaining: 0,
            },
            MechanismCardView {
                name: "Song of Marching".to_string(),
                action_cost: "Standard".to_string(),
                summary: "Hustle without nonlethal fatigue".to_string(),
                uses_max: 0,
                uses_remaining: 0,
            },
        ],
        ..SheetExtras::default()
    };

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let cfg = TexExportConfig::default();
        let compile_cfg = CompileConfig::default();
        let pdf = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("Skald 3-subordinate compile failed: {err}"),
        };
        let vbox_warnings: Vec<&String> = pdf
            .log_warnings
            .iter()
            .filter(|w| w.contains("Overfull \\vbox"))
            .collect();
        assert!(
            vbox_warnings.is_empty(),
            "Skald PDF must have zero Overfull \\vbox warnings: {vbox_warnings:?}"
        );
        if let Some(info_pages) = inspect_pdfinfo_page_count(&pdf.bytes) {
            assert_eq!(info_pages, pdf.page_count);
        }
        let text = extract_pdf_text(&pdf.bytes);
        assert!(text.contains("Fenrir"));
        assert!(text.contains("Astrid Shieldmaiden"));
        assert!(text.contains("Muninn"));
        assert!(text.contains("Inspired Rage"));
        assert!(text.contains("Song of Marching"));
    }
}

#[test]
fn qa_stress_cjk_unicode_character_compiles_cleanly_with_tex_escaping() {
    let mut snap = rich_hero_snapshot();
    snap.name = "天穹魔导士·林墨".to_string();
    snap.race_id = "天裔人类".to_string();
    snap.languages = vec![
        "通用语".to_string(),
        "龙语".to_string(),
        "天界语".to_string(),
    ];
    snap.spell_access.insert(
        "Wizard".to_string(),
        vec![
            pcgen_engine_core::magic::AccessibleSpell {
                spell: "星陨术 (100% & #1)".to_string(),
                level: 1,
                power: pcgen_core::SpellPowerType::Arcane,
                known: true,
                prohibited: false,
                source_list: "Wizard".to_string(),
            },
            pcgen_engine_core::magic::AccessibleSpell {
                spell: "护盾术 \\input{/etc/passwd}".to_string(),
                level: 1,
                power: pcgen_core::SpellPowerType::Arcane,
                known: true,
                prohibited: false,
                source_list: "Wizard".to_string(),
            },
        ],
    );

    let extras = SheetExtras {
        active_archetypes: vec!["星辰秘术师".to_string()],
        metamagic_notes: vec!["瞬发施法 · $50% 魔力强化 ^^5c".to_string()],
        feature_nodes: vec![FeatureTreeEntry {
            slot_path: "features.linmo.awakening".to_string(),
            name: "灵脉觉醒".to_string(),
            ui_series_group: "奥术血脉".to_string(),
            detail: "青霜剑共鸣 +2".to_string(),
            active: true,
            suppressed_reason: None,
        }],
        ..SheetExtras::default()
    };

    let cfg = TexExportConfig::default();
    let doc = match render_sheet_with_extras(&snap, &RuleLens::pf1_core(), &cfg, &extras) {
        Ok(d) => d,
        Err(err) => panic!("CJK render_sheet failed: {err}"),
    };
    assert!(!doc.source.contains("\\input{/etc/passwd}"));
    assert!(!doc.source.contains("^^5c"));

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let compile_cfg = CompileConfig::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("CJK LuaLaTeX compile 1 failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &extras,
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("CJK LuaLaTeX compile 2 failed: {err}"),
        };
        assert_eq!(
            pdf1.page_count, 4,
            "standard CJK sheet must stay strictly 4 pages"
        );
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert_eq!(pdf1.bytes, pdf2.bytes);
        let vbox_warnings: Vec<&String> = pdf1
            .log_warnings
            .iter()
            .filter(|w| w.contains("Overfull \\vbox"))
            .collect();
        assert!(
            vbox_warnings.is_empty(),
            "CJK PDF must have zero Overfull \\vbox warnings: {vbox_warnings:?}"
        );
        let text = extract_pdf_text(&pdf1.bytes);
        assert!(text.contains("天穹魔导士"));
        assert!(text.contains("林墨"));
        assert!(text.contains("星陨术"));
        assert!(text.contains("灵脉觉醒"));
        verify_pdftoppm_renders_png(&pdf1.bytes, 4);
    }
}

#[test]
fn stat_dag_provenance_annotation_renders_on_page1_preserving_4page_determinism() {
    use pcgen_engine_core::{ProvenanceTerm, StatProvenance};

    let mut snap = rich_hero_snapshot();
    snap.stat_provenance.insert(
        "AC".to_string(),
        StatProvenance {
            metric: "AC".to_string(),
            total: 23,
            terms: vec![
                ProvenanceTerm::active("Base", "Base", 10, "Base AC"),
                ProvenanceTerm::active("Armor", "Armor", 6, "Mithral Chain Shirt +2"),
                ProvenanceTerm::active("Dex", "Ability", 4, "Dexterity"),
                ProvenanceTerm::active("Deflection", "Deflection", 2, "Ring of Protection +2"),
                ProvenanceTerm::suppressed("Deflection", "Deflection", 1, "Ring of Protection +1"),
                ProvenanceTerm::active("NaturalArmor", "NaturalArmor", 1, "Amulet +1"),
            ],
        },
    );
    snap.stat_provenance.insert(
        "Fortitude".to_string(),
        StatProvenance {
            metric: "Fortitude".to_string(),
            total: 7,
            terms: vec![
                ProvenanceTerm::active("Base", "Base", 5, "Class Progression"),
                ProvenanceTerm::active("Con", "Ability", 2, "CON Modifier"),
            ],
        },
    );
    snap.stat_provenance.insert(
        "Reflex".to_string(),
        StatProvenance {
            metric: "Reflex".to_string(),
            total: 6,
            terms: vec![
                ProvenanceTerm::active("Base", "Base", 2, "Class Progression"),
                ProvenanceTerm::active("Dex", "Ability", 4, "DEX Modifier"),
            ],
        },
    );
    snap.stat_provenance.insert(
        "Will".to_string(),
        StatProvenance {
            metric: "Will".to_string(),
            total: 5,
            terms: vec![
                ProvenanceTerm::active("Base", "Base", 3, "Class Progression"),
                ProvenanceTerm::active("Wis", "Ability", 2, "WIS Modifier"),
            ],
        },
    );

    let cfg = TexExportConfig::default();
    let doc = match render_sheet(&snap, &RuleLens::pf1_core(), &cfg) {
        Ok(d) => d,
        Err(err) => panic!("render_sheet failed: {err}"),
    };
    assert!(
        doc.source
            .contains("\\textbf{AC:} 10 Base + 6 Arm + 4 Dex + 2 Defl + 1 Nat"),
        "expected compact AC provenance line on Page 1"
    );
    assert!(
        doc.source.contains("F: +5 Base + 2 Con"),
        "expected compact saves provenance line on Page 1"
    );

    if std::path::Path::new("/usr/bin/lualatex").is_file() {
        let compile_cfg = CompileConfig::default();
        let pdf1 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &SheetExtras::default(),
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 1 failed: {err}"),
        };
        let pdf2 = match compile_sheet_pdf_with_extras(
            &snap,
            &RuleLens::pf1_core(),
            &cfg,
            &SheetExtras::default(),
            &compile_cfg,
        ) {
            Ok(p) => p,
            Err(err) => panic!("LuaLaTeX compile 2 failed: {err}"),
        };
        assert_eq!(pdf1.page_count, 4);
        assert_eq!(pdf1.sha256_hex, pdf2.sha256_hex);
        assert_eq!(pdf1.bytes, pdf2.bytes);
    }
}
