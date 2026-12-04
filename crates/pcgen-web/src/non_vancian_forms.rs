//! Zero-JS declarative encounter forms and action handlers for the five non-Vancian subsystems:
//! - Tome of Magic: Pact Binding (Vestiges), Shadow Magic (Mysteries), Truenaming (Utterances)
//! - Tome of Battle: Martial Adepts (Maneuvers & Stances)
//! - Magic of Incarnum: Soulmelds, Chakra Binds, and Essentia

use crate::form_spec::{
    datalist, paragraph, DetailsSpec, FieldBuilder, FieldDef as F, FormSpec, SectionSpec,
    SelectOption, StatusList, TableSpec,
};
use crate::forms::value;
use pcgen_core::class_play::PactQuality;
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_engine::class_play::PlayResult;
use pcgen_engine::{
    CharacterDraft, CharacterSnapshot, Engine, IncarnumSnapshot, MartialAdeptSnapshot,
    PactBindingSnapshot, ShadowMagicSnapshot, TruenamingSnapshot,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Strongly-typed `/class-play` operations covering all 14 non-Vancian engine actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum NonVancianOp {
    BindVestige,
    ExpelVestige,
    CastMystery,
    RefreshMysteries,
    SpeakUtterance,
    RefreshUtterances,
    ReadyManeuvers,
    InitiateManeuver,
    RecoverManeuvers,
    SwitchStance,
    ShapeSoulmeld,
    BindChakra,
    InvestEssentia,
    UnshapeSoulmelds,
}

/// Returns true when the evaluated snapshot exposes at least one non-Vancian subsystem.
pub(crate) fn has_snapshot_subsystems(snap: &CharacterSnapshot) -> bool {
    snap.pact_binding.is_some()
        || snap.shadow_magic.is_some()
        || snap.truenaming.is_some()
        || snap.martial_adept.is_some()
        || snap.incarnum.is_some()
}

fn has_pact_binding(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    snap.pact_binding.is_some() || !d.class_play.non_vancian.bound_vestiges.is_empty()
}

fn has_shadow_magic(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    snap.shadow_magic.is_some() || !d.class_play.non_vancian.mysteries_cast_today.is_empty()
}

fn has_truenaming(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    snap.truenaming.is_some() || !d.class_play.non_vancian.utterances_spoken_today.is_empty()
}

fn has_martial_adept(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    let nv = &d.class_play.non_vancian;
    snap.martial_adept.is_some()
        || !nv.martial_readied_maneuvers.is_empty()
        || !nv.martial_expended_maneuvers.is_empty()
        || nv.martial_active_stance.is_some()
}

fn has_incarnum(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    let nv = &d.class_play.non_vancian;
    snap.incarnum.is_some()
        || !nv.incarnum_shaped_soulmelds.is_empty()
        || !nv.incarnum_chakra_binds.is_empty()
        || !nv.incarnum_invested_essentia.is_empty()
}

/// Returns true when the character has any non-Vancian track or persisted encounter state.
pub(crate) fn has_active_subsystems(snap: &CharacterSnapshot, d: &CharacterDraft) -> bool {
    has_pact_binding(snap, d)
        || has_shadow_magic(snap, d)
        || has_truenaming(snap, d)
        || has_martial_adept(snap, d)
        || has_incarnum(snap, d)
}

pub(crate) fn mystery_grade_label(grade: MysteryGrade) -> &'static str {
    match grade {
        MysteryGrade::Fundamental => "Fundamental",
        MysteryGrade::Apprentice => "Apprentice",
        MysteryGrade::Initiate => "Initiate",
        MysteryGrade::Master => "Master",
    }
}

fn pact_quality_label(quality: PactQuality) -> &'static str {
    match quality {
        PactQuality::Good => "Good",
        PactQuality::Poor => "Poor",
    }
}

fn lexicon_label(lexicon: UtteranceLexicon) -> &'static str {
    match lexicon {
        UtteranceLexicon::EvolvingMind => "Evolving Mind",
        UtteranceLexicon::CraftedTool => "Crafted Tool",
        UtteranceLexicon::PerfectedMap => "Perfected Map",
    }
}

fn nv_form(op: &str, submit: &str, view: &str) -> FormSpec {
    FormSpec::new(op, submit).when(!view.is_empty(), |f| f.hidden("view", view))
}

/// Render active non-Vancian encounter panels inside `<section id="non-vancian">`.
///
/// Emits nothing for characters without any non-Vancian track or persisted state.
pub(crate) fn render(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
    snap: &CharacterSnapshot,
    view: &str,
) {
    if !has_active_subsystems(snap, d) {
        return;
    }
    let rev = d.class_play.revision;
    SectionSpec::new("non-vancian", "Non-Vancian subsystems")
        .intro("Manage active Tome of Magic, Tome of Battle, and Magic of Incarnum encounter state. Only subsystems present on this character are shown.")
        .render(out, |out| {
            if has_pact_binding(snap, d) {
                render_pact_binding(out, id, rev, d, engine, snap.pact_binding.as_ref(), view);
            }
            if has_shadow_magic(snap, d) {
                render_shadow_magic(out, id, rev, d, engine, snap.shadow_magic.as_ref(), view);
            }
            if has_truenaming(snap, d) {
                render_truenaming(out, id, rev, d, engine, snap.truenaming.as_ref(), view);
            }
            if has_martial_adept(snap, d) {
                render_martial_adept(out, id, rev, d, engine, snap.martial_adept.as_ref(), view);
            }
            if has_incarnum(snap, d) {
                render_incarnum(out, id, rev, d, engine, snap.incarnum.as_ref(), view);
            }
        });
}

fn render_pact_binding(
    out: &mut String,
    id: &str,
    rev: u64,
    d: &CharacterDraft,
    engine: &Engine,
    pact: Option<&PactBindingSnapshot>,
    view: &str,
) {
    DetailsSpec::new("Pact Binding · Vestiges")
        .open(true)
        .render(out, |out| {
            if let Some(p) = pact {
                let mut strip = StatusList::new()
                    .labeled(
                        "Effective Binder Level",
                        p.effective_binder_level.to_string(),
                    )
                    .labeled(
                        "Binding check bonus",
                        format!("{:+}", p.binding_check_bonus),
                    )
                    .labeled("Max vestige level", format!("L{}", p.max_vestige_level))
                    .labeled(
                        "Bound vestiges",
                        format!("{}/{}", p.bound_vestiges.len(), p.max_simultaneous_vestiges),
                    );
                if p.pact_augmentations > 0 {
                    strip.push_labeled("Pact augmentations", p.pact_augmentations.to_string());
                }
                strip.render_strip(out);
                if !p.soul_guardian_immunities.is_empty() {
                    paragraph(
                        out,
                        &format!(
                            "Soul Guardian immunities: {}",
                            p.soul_guardian_immunities.join(", ")
                        ),
                    );
                }
            }

            let mut table = TableSpec::new([
                "Vestige",
                "Level",
                "Check vs DC",
                "Pact",
                "Sign",
                "Granted abilities",
            ])
            .empty_message("No vestiges currently bound.");
            let mut expel_targets: Vec<(String, String)> = Vec::new();
            if let Some(p) = pact {
                for v in &p.bound_vestiges {
                    let sign_text = if v.sign_shown {
                        if v.sign.is_empty() {
                            "Shown".to_string()
                        } else {
                            format!("Shown ({})", v.sign)
                        }
                    } else {
                        "Suppressed".to_string()
                    };
                    let abilities = if v.granted_abilities.is_empty() {
                        "—".to_string()
                    } else {
                        v.granted_abilities.join(", ")
                    };
                    table = table.row([
                        v.name.clone(),
                        format!("L{}", v.level),
                        format!("{} vs DC {}", v.binding_check, v.binding_dc),
                        pact_quality_label(v.pact_quality).to_string(),
                        sign_text,
                        abilities,
                    ]);
                    expel_targets.push((v.vestige_id.clone(), v.name.clone()));
                }
            } else {
                for v in &d.class_play.non_vancian.bound_vestiges {
                    table = table.row([
                        v.vestige_id.clone(),
                        "—".to_string(),
                        v.binding_check.to_string(),
                        pact_quality_label(v.pact_quality).to_string(),
                        if v.sign_shown { "Shown" } else { "Suppressed" }.to_string(),
                        "—".to_string(),
                    ]);
                    expel_targets.push((v.vestige_id.clone(), v.vestige_id.clone()));
                }
            }
            table.render(out);

            for (vestige_id, name) in &expel_targets {
                nv_form("expel_vestige", &format!("Expel {name}"), view)
                    .hidden("vestige_id", vestige_id)
                    .render(out, id, rev);
            }

            let max_lvl = pact.map(|p| p.max_vestige_level).unwrap_or(u32::MAX);
            let mut vestige_names: Vec<(u32, &str)> = engine
                .pack()
                .vestiges
                .values()
                .filter(|v| v.level <= max_lvl)
                .map(|v| (v.level, v.name.as_str()))
                .collect();
            vestige_names.sort_unstable();
            datalist(
                out,
                "non-vancian-vestiges",
                vestige_names.iter().map(|&(_, name)| name),
            );

            nv_form("bind_vestige", "Bind vestige", view)
                .heading("Bind a vestige")
                .datalist_input(
                    "Vestige ID or name",
                    "vestige_id",
                    "",
                    "text",
                    "non-vancian-vestiges",
                )
                .defs(&[
                    F::NumVal("Soul Binding d20 roll", "d20_roll", "10"),
                    F::NumVal("Misc binding check bonus", "misc_bonus", "0"),
                    F::Check(
                        "Suppress physical sign (Good pact, EBL 2+)",
                        "suppress_sign",
                    ),
                ])
                .render(out, id, rev);
        });
}

fn render_shadow_magic(
    out: &mut String,
    id: &str,
    rev: u64,
    d: &CharacterDraft,
    engine: &Engine,
    shadow: Option<&ShadowMagicSnapshot>,
    view: &str,
) {
    DetailsSpec::new("Shadow Magic · Mysteries")
        .open(true)
        .render(out, |out| {
            if let Some(s) = shadow {
                StatusList::new()
                    .labeled(
                        "Effective Shadowcaster Level",
                        s.effective_shadowcaster_level.to_string(),
                    )
                    .labeled(
                        "Max mystery",
                        format!(
                            "L{} ({})",
                            s.max_mystery_level,
                            mystery_grade_label(s.max_mystery_grade)
                        ),
                    )
                    .labeled(
                        "Casting / Save DC",
                        format!(
                            "{} / {}+lvl ({})",
                            s.casting_ability, s.save_dc_base, s.save_dc_ability
                        ),
                    )
                    .labeled(
                        "Known limits",
                        format!(
                            "{} fund. / {} myst.",
                            s.fundamentals_known_limit, s.mysteries_known_limit
                        ),
                    )
                    .render_strip(out);
                if !s.uses_per_mystery_by_grade.is_empty() {
                    let summary = s
                        .uses_per_mystery_by_grade
                        .iter()
                        .map(|(grade, uses)| {
                            let mode = s
                                .cast_mode_by_grade
                                .get(grade)
                                .map(|m| format!(" [{m}]"))
                                .unwrap_or_default();
                            if *grade == MysteryGrade::Fundamental && s.fundamentals_at_will {
                                format!("{} at-will{mode}", mystery_grade_label(*grade))
                            } else {
                                format!("{} {uses}/day{mode}", mystery_grade_label(*grade))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" · ");
                    paragraph(out, &format!("Daily uses per mystery: {summary}"));
                }
            }

            let mut table = TableSpec::new(["Mystery", "Cast today", "Remaining"])
                .empty_message("No mysteries cast today.");
            let cast_map = shadow
                .map(|s| &s.mysteries_cast_today)
                .unwrap_or(&d.class_play.non_vancian.mysteries_cast_today);
            for (mystery_id, spent) in cast_map {
                let remaining = shadow
                    .and_then(|s| s.mystery_uses_remaining.get(mystery_id).copied())
                    .map(|r| r.to_string())
                    .unwrap_or_else(|| "—".to_string());
                table = table.row([mystery_id.clone(), spent.to_string(), remaining]);
            }
            table.render(out);

            let mut mystery_names: Vec<(u32, &str)> = engine
                .pack()
                .mysteries
                .values()
                .filter(|m| {
                    shadow.is_none_or(|s| {
                        m.level <= s.max_mystery_level
                            && m.grade <= s.max_mystery_grade
                            && (m.classes.is_empty()
                                || s.casting_classes.iter().any(|c| {
                                    m.classes
                                        .iter()
                                        .any(|allowed| allowed.eq_ignore_ascii_case(c))
                                }))
                    })
                })
                .map(|m| (m.level, m.name.as_str()))
                .collect();
            mystery_names.sort_unstable();
            datalist(
                out,
                "non-vancian-mysteries",
                mystery_names.iter().map(|&(_, name)| name),
            );

            nv_form("cast_mystery", "Cast mystery", view)
                .heading("Cast a mystery")
                .datalist_input(
                    "Mystery ID or name",
                    "mystery_id",
                    "",
                    "text",
                    "non-vancian-mysteries",
                )
                .render(out, id, rev);
            nv_form("refresh_mysteries", "Refresh daily mysteries (rest)", view)
                .render(out, id, rev);
        });
}

fn render_truenaming(
    out: &mut String,
    id: &str,
    rev: u64,
    d: &CharacterDraft,
    engine: &Engine,
    tn: Option<&TruenamingSnapshot>,
    view: &str,
) {
    DetailsSpec::new("Truenaming · Utterances & Law of Resistance")
        .open(true)
        .render(out, |out| {
            if let Some(t) = tn {
                StatusList::new()
                    .labeled(
                        "Effective Truenamer Level",
                        t.effective_truenamer_level.to_string(),
                    )
                    .labeled("Truespeak bonus", format!("{:+}", t.truespeak_bonus))
                    .labeled(
                        "Save DC base",
                        format!("{}+lvl ({})", t.save_dc_base, t.save_dc_ability),
                    )
                    .labeled(
                        "Known (EM / CT / PM)",
                        format!(
                            "{} / {} / {}",
                            t.evolving_mind_known_limit,
                            t.crafted_tool_known_limit,
                            t.perfected_map_known_limit
                        ),
                    )
                    .render_strip(out);
                if !t.max_level_by_lexicon.is_empty() {
                    let lex = t
                        .max_level_by_lexicon
                        .iter()
                        .map(|(l, lvl)| format!("{} max L{lvl}", lexicon_label(*l)))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    paragraph(out, &format!("Accessible lexicons: {lex}"));
                }
            }

            let mut table =
                TableSpec::new(["Utterance", "Successes today", "Law of Resistance DC mod"])
                    .empty_message("No utterances spoken today (Law of Resistance at +0 DC).");
            let spoken_map = tn
                .map(|t| &t.utterances_spoken_today)
                .unwrap_or(&d.class_play.non_vancian.utterances_spoken_today);
            for (utterance_id, count) in spoken_map {
                let dc_mod = tn
                    .and_then(|t| t.law_of_resistance_modifiers.get(utterance_id).copied())
                    .unwrap_or_else(|| count.saturating_mul(2));
                table = table.row([
                    utterance_id.clone(),
                    count.to_string(),
                    format!("+{dc_mod} DC"),
                ]);
            }
            table.render(out);

            let mut utterance_names: Vec<(u32, &str)> = engine
                .pack()
                .utterances
                .values()
                .filter(|u| {
                    tn.is_none_or(|t| {
                        let max_lvl = t.max_level_by_lexicon.get(&u.lexicon).copied().unwrap_or(0);
                        max_lvl > 0 && u.level <= max_lvl
                    })
                })
                .map(|u| (u.level, u.name.as_str()))
                .collect();
            utterance_names.sort_unstable();
            datalist(
                out,
                "non-vancian-utterances",
                utterance_names.iter().map(|&(_, name)| name),
            );

            nv_form("speak_utterance", "Speak utterance", view)
                .heading("Speak an utterance")
                .note("Truespeak DC = 15 + 2 × target CR/level + 2 × prior successes today.")
                .datalist_input(
                    "Utterance ID or name",
                    "utterance_id",
                    "",
                    "text",
                    "non-vancian-utterances",
                )
                .defs(&[
                    F::NumVal("Target CR or level", "target_cr_or_level", "1"),
                    F::NumVal("Truespeak d20 roll", "d20_roll", "10"),
                    F::NumVal("Misc Truespeak bonus", "misc_bonus", "0"),
                ])
                .render(out, id, rev);
            nv_form("refresh_utterances", "Reset Law of Resistance (rest)", view)
                .render(out, id, rev);
        });
}

fn render_martial_adept(
    out: &mut String,
    id: &str,
    rev: u64,
    d: &CharacterDraft,
    engine: &Engine,
    martial: Option<&MartialAdeptSnapshot>,
    view: &str,
) {
    let nv = &d.class_play.non_vancian;
    DetailsSpec::new("Martial Adepts · Maneuvers & Stances")
        .open(true)
        .render(out, |out| {
            if let Some(m) = martial {
                StatusList::new()
                    .labeled(
                        "Highest Initiator Level",
                        format!("IL {}", m.highest_initiator_level),
                    )
                    .labeled("Max maneuver level", format!("L{}", m.max_maneuver_level))
                    .labeled(
                        "Readied maneuvers",
                        format!("{}/{}", m.readied_maneuvers.len(), m.total_readied_limit),
                    )
                    .labeled(
                        "Available / Expended",
                        format!(
                            "{} / {}",
                            m.available_maneuvers.len(),
                            m.expended_maneuvers.len()
                        ),
                    )
                    .labeled(
                        "Active stance",
                        m.active_stance.as_deref().unwrap_or("None"),
                    )
                    .render_strip(out);

                if !m.tracks.is_empty() {
                    let mut tracks_tbl = TableSpec::new([
                        "Class",
                        "IL",
                        "Max Lvl",
                        "Known",
                        "Readied",
                        "Stances",
                        "Disciplines",
                    ]);
                    for track in &m.tracks {
                        tracks_tbl = tracks_tbl.row([
                            track.class_id.clone(),
                            track.initiator_level.to_string(),
                            format!("L{}", track.max_maneuver_level),
                            track.maneuvers_known_limit.to_string(),
                            track.maneuvers_readied_limit.to_string(),
                            track.stances_known_limit.to_string(),
                            track.disciplines.join(", "),
                        ]);
                    }
                    tracks_tbl.render(out);
                }
            }

            let readied = martial
                .map(|m| m.readied_maneuvers.as_slice())
                .unwrap_or(&nv.martial_readied_maneuvers);
            let expended_set: BTreeSet<String> = martial
                .map(|m| {
                    m.expended_maneuvers
                        .iter()
                        .map(|s| s.to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_else(|| {
                    nv.martial_expended_maneuvers
                        .iter()
                        .map(|s| s.to_ascii_lowercase())
                        .collect()
                });
            let mut readied_tbl = TableSpec::new(["Readied maneuver", "Status"])
                .empty_message("No maneuvers currently readied.");
            for name in readied {
                let status = if expended_set.contains(&name.to_ascii_lowercase()) {
                    "Expended"
                } else {
                    "Available"
                };
                readied_tbl = readied_tbl.row([name.as_str(), status]);
            }
            readied_tbl.render(out);

            let accessible = |discipline: &str, level: u32| -> bool {
                martial.is_none_or(|m| {
                    m.tracks.iter().any(|t| {
                        t.disciplines
                            .iter()
                            .any(|disc| disc.eq_ignore_ascii_case(discipline))
                            && level <= t.max_maneuver_level
                    })
                })
            };
            let mut maneuver_names: Vec<(u32, &str)> = engine
                .pack()
                .maneuvers
                .values()
                .filter(|m| !m.stance && accessible(&m.discipline, m.level))
                .map(|m| (m.level, m.name.as_str()))
                .collect();
            maneuver_names.sort_unstable();
            datalist(
                out,
                "non-vancian-maneuvers",
                maneuver_names.iter().map(|&(_, name)| name),
            );
            let mut stance_names: Vec<(u32, &str)> = engine
                .pack()
                .maneuvers
                .values()
                .filter(|m| m.stance && accessible(&m.discipline, m.level))
                .map(|m| (m.level, m.name.as_str()))
                .collect();
            stance_names.sort_unstable();
            datalist(
                out,
                "non-vancian-stances",
                stance_names.iter().map(|&(_, name)| name),
            );

            nv_form("ready_maneuvers", "Ready maneuvers", view)
                .heading("Ready maneuvers")
                .textarea(
                    "Readied maneuvers (semicolon- or newline-separated)",
                    "maneuvers",
                    readied.join("; "),
                )
                .render(out, id, rev);

            let available: Vec<&str> = martial
                .map(|m| m.available_maneuvers.iter().map(String::as_str).collect())
                .unwrap_or_else(|| {
                    readied
                        .iter()
                        .filter(|name| !expended_set.contains(&name.to_ascii_lowercase()))
                        .map(String::as_str)
                        .collect()
                });
            let init_form = nv_form("initiate_maneuver", "Initiate maneuver", view)
                .heading("Initiate a readied maneuver");
            let init_form = if available.is_empty() {
                init_form.datalist_input(
                    "Maneuver name",
                    "maneuver_name",
                    "",
                    "text",
                    "non-vancian-maneuvers",
                )
            } else {
                init_form.select_values("Available maneuver", "maneuver_name", available, None)
            };
            init_form.render(out, id, rev);

            let expended_list: Vec<&str> = martial
                .map(|m| m.expended_maneuvers.iter().map(String::as_str).collect())
                .unwrap_or_else(|| {
                    nv.martial_expended_maneuvers
                        .iter()
                        .map(String::as_str)
                        .collect()
                });
            let recover_form = nv_form("recover_maneuvers", "Recover maneuvers", view)
                .heading("Recover expended maneuvers")
                .when(!expended_list.is_empty(), |f| {
                    let mut opts = vec![SelectOption::new("", "All expended maneuvers")];
                    opts.extend(expended_list.iter().map(|&name| SelectOption::same(name)));
                    f.select("Recover target", "maneuver_name", opts)
                });
            recover_form.render(out, id, rev);

            let active_stance = martial
                .and_then(|m| m.active_stance.as_deref())
                .or(nv.martial_active_stance.as_deref())
                .unwrap_or("");
            nv_form("switch_stance", "Switch stance", view)
                .heading("Switch active stance")
                .datalist_input(
                    "Stance name",
                    "stance_name",
                    active_stance,
                    "text",
                    "non-vancian-stances",
                )
                .render(out, id, rev);
        });
}

fn render_incarnum(
    out: &mut String,
    id: &str,
    rev: u64,
    d: &CharacterDraft,
    engine: &Engine,
    inc: Option<&IncarnumSnapshot>,
    view: &str,
) {
    let nv = &d.class_play.non_vancian;
    DetailsSpec::new("Magic of Incarnum · Soulmelds, Chakras & Essentia")
        .open(true)
        .render(out, |out| {
            if let Some(i) = inc {
                StatusList::new()
                    .labeled("Meldshaper Level", i.meldshaper_level.to_string())
                    .labeled(
                        "Essentia invested / pool",
                        format!("{}/{}", i.invested_essentia_total, i.essentia_pool),
                    )
                    .labeled("Uninvested essentia", i.uninvested_essentia.to_string())
                    .labeled(
                        "Shaped soulmelds",
                        format!("{}/{}", i.shaped_soulmelds.len(), i.max_soulmelds),
                    )
                    .labeled(
                        "Chakra binds",
                        format!("{}/{}", i.chakra_binds.len(), i.max_chakra_binds),
                    )
                    .labeled("Base capacity", i.base_essentia_capacity.to_string())
                    .render_strip(out);
                if !i.unlocked_chakras.is_empty() {
                    paragraph(
                        out,
                        &format!("Unlocked chakras: {}", i.unlocked_chakras.join(", ")),
                    );
                }
            }

            let shaped = inc
                .map(|i| i.shaped_soulmelds.as_slice())
                .unwrap_or(&nv.incarnum_shaped_soulmelds);
            let binds = inc
                .map(|i| &i.chakra_binds)
                .unwrap_or(&nv.incarnum_chakra_binds);
            let invested = inc
                .map(|i| &i.invested_essentia)
                .unwrap_or(&nv.incarnum_invested_essentia);

            let mut receptacles: Vec<String> = shaped.to_vec();
            if let Some(i) = inc {
                for key in i.receptacle_capacities.keys() {
                    if !receptacles.iter().any(|r| r.eq_ignore_ascii_case(key)) {
                        receptacles.push(key.clone());
                    }
                }
            }
            for key in invested.keys() {
                if !receptacles.iter().any(|r| r.eq_ignore_ascii_case(key)) {
                    receptacles.push(key.clone());
                }
            }

            let mut table = TableSpec::new(["Receptacle", "Chakra bind", "Invested / Capacity"])
                .empty_message("No soulmelds shaped or essentia receptacles active.");
            for target in &receptacles {
                let bound_chakras: Vec<&str> = binds
                    .iter()
                    .filter(|(_, meld)| meld.eq_ignore_ascii_case(target))
                    .map(|(chakra, _)| chakra.as_str())
                    .collect();
                let bind_label = if bound_chakras.is_empty() {
                    "—".to_string()
                } else {
                    bound_chakras.join(", ")
                };
                let pts = invested
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(target))
                    .map(|(_, &v)| v)
                    .unwrap_or(0);
                let cap_str = inc
                    .and_then(|i| {
                        i.receptacle_capacities
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(target))
                            .map(|(_, &c)| c.to_string())
                    })
                    .unwrap_or_else(|| "—".to_string());
                table = table.row([target.clone(), bind_label, format!("{pts} / {cap_str}")]);
            }
            table.render(out);

            let has_shape_feat = d
                .abilities
                .iter()
                .any(|(_, feat)| feat.eq_ignore_ascii_case("Shape Soulmeld"));
            let mut meld_names: Vec<&str> = engine
                .pack()
                .soulmelds
                .values()
                .filter(|s| {
                    has_shape_feat
                        || s.classes.is_empty()
                        || inc.is_none_or(|i| {
                            i.meldshaping_classes.iter().any(|c| {
                                s.classes
                                    .iter()
                                    .any(|allowed| allowed.eq_ignore_ascii_case(c))
                            })
                        })
                })
                .map(|s| s.name.as_str())
                .collect();
            meld_names.sort_unstable();
            datalist(out, "non-vancian-soulmelds", meld_names);

            nv_form("shape_soulmeld", "Shape soulmeld", view)
                .heading("Shape a soulmeld")
                .datalist_input(
                    "Soulmeld ID or name",
                    "soulmeld_id",
                    "",
                    "text",
                    "non-vancian-soulmelds",
                )
                .render(out, id, rev);

            let bind_form = nv_form("bind_chakra", "Bind chakra", view).heading("Bind a chakra");
            let bind_form = if shaped.is_empty() {
                bind_form.datalist_input(
                    "Shaped soulmeld",
                    "soulmeld_id",
                    "",
                    "text",
                    "non-vancian-soulmelds",
                )
            } else {
                bind_form.select_values("Shaped soulmeld", "soulmeld_id", shaped, None)
            };
            let bind_form = match inc.filter(|i| !i.unlocked_chakras.is_empty()) {
                Some(i) => {
                    bind_form.select_values("Chakra slot", "chakra", &i.unlocked_chakras, None)
                }
                None => bind_form.text("Chakra slot", "chakra", ""),
            };
            bind_form.render(out, id, rev);

            let invest_form =
                nv_form("invest_essentia", "Invest essentia", view).heading("Invest essentia");
            let invest_form = match inc.filter(|i| !i.receptacle_capacities.is_empty()) {
                Some(i) => {
                    let opts = i.receptacle_capacities.iter().map(|(target, cap)| {
                        SelectOption::new(target, format!("{target} (cap {cap})"))
                    });
                    invest_form.select("Receptacle", "target", opts)
                }
                None => invest_form.text("Receptacle", "target", ""),
            };
            invest_form
                .defs(&[F::NumVal("Essentia points (0 to reclaim)", "points", "1")])
                .render(out, id, rev);

            nv_form(
                "unshape_soulmelds",
                "Unshape all soulmelds & reclaim essentia",
                view,
            )
            .render(out, id, rev);
        });
}

fn required_trimmed<'a>(
    f: &'a BTreeMap<String, String>,
    key: &str,
    empty_err: &str,
) -> Result<&'a str, String> {
    let raw = value(f, key)?;
    if raw.is_empty() {
        Err(empty_err.into())
    } else {
        Ok(raw)
    }
}

fn parse_u32(f: &BTreeMap<String, String>, key: &str, err: &str) -> Result<u32, String> {
    value(f, key)?.parse::<u32>().map_err(|_| err.into())
}

fn parse_opt_i32(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> Result<Option<i32>, String> {
    f.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<i32>().map_err(|_| err.into()))
        .transpose()
}

/// Execute a typed non-Vancian encounter action against the engine.
pub(crate) fn execute(
    op: NonVancianOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match op {
        NonVancianOp::BindVestige => {
            let vestige_id = required_trimmed(f, "vestige_id", "Choose a vestige to bind")?;
            let d20_roll = parse_u32(f, "d20_roll", "Invalid binding d20 roll")?;
            let misc_bonus =
                parse_opt_i32(f, "misc_bonus", "Invalid binding misc bonus")?.unwrap_or(0);
            let suppress_sign = f.contains_key("suppress_sign");
            engine
                .bind_vestige(d, vestige_id, d20_roll, misc_bonus, suppress_sign)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::ExpelVestige => {
            let vestige_id = required_trimmed(f, "vestige_id", "Choose a vestige to expel")?;
            engine
                .expel_vestige(d, vestige_id)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::CastMystery => {
            let mystery_id = required_trimmed(f, "mystery_id", "Choose a mystery to cast")?;
            engine
                .cast_mystery(d, mystery_id)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::RefreshMysteries => engine.refresh_mysteries(d).map_err(|e| e.to_string()),
        NonVancianOp::SpeakUtterance => {
            let utterance_id = required_trimmed(f, "utterance_id", "Choose an utterance to speak")?;
            let target_cr_or_level =
                parse_u32(f, "target_cr_or_level", "Invalid target CR or level")?;
            let d20_roll = parse_u32(f, "d20_roll", "Invalid Truespeak d20 roll")?;
            let misc_bonus =
                parse_opt_i32(f, "misc_bonus", "Invalid Truespeak misc bonus")?.unwrap_or(0);
            engine
                .speak_utterance(d, utterance_id, target_cr_or_level, d20_roll, misc_bonus)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::RefreshUtterances => engine.refresh_utterances(d).map_err(|e| e.to_string()),
        NonVancianOp::ReadyManeuvers => {
            let maneuvers: Vec<String> = value(f, "maneuvers")?
                .split([';', '\n'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            engine
                .ready_maneuvers(d, &maneuvers)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::InitiateManeuver => {
            let maneuver_name =
                required_trimmed(f, "maneuver_name", "Choose a maneuver to initiate")?;
            engine
                .initiate_maneuver(d, maneuver_name)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::RecoverManeuvers => {
            let maneuver_name = f
                .get("maneuver_name")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty());
            engine
                .recover_maneuvers(d, maneuver_name)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::SwitchStance => {
            let stance_name = required_trimmed(f, "stance_name", "Choose a stance")?;
            engine
                .switch_stance(d, stance_name)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::ShapeSoulmeld => {
            let soulmeld_id = required_trimmed(f, "soulmeld_id", "Choose a soulmeld to shape")?;
            engine
                .shape_soulmeld(d, soulmeld_id)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::BindChakra => {
            let soulmeld_id = required_trimmed(f, "soulmeld_id", "Choose a soulmeld to bind")?;
            let chakra = required_trimmed(f, "chakra", "Choose a chakra slot")?;
            engine
                .bind_chakra(d, soulmeld_id, chakra)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::InvestEssentia => {
            let target = required_trimmed(f, "target", "Choose an essentia receptacle")?;
            let points = parse_u32(f, "points", "Invalid essentia points")?;
            engine
                .invest_essentia(d, target, points)
                .map_err(|e| e.to_string())
        }
        NonVancianOp::UnshapeSoulmelds => engine.unshape_soulmelds(d).map_err(|e| e.to_string()),
    }
}
