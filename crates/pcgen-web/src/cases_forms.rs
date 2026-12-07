use super::form_spec::{DetailsSpec, SectionSpec, StatusList};
use super::ui::{escape, url};
use super::*;
use pcgen_engine_cases::EngineCasesExt;
use std::collections::BTreeSet;
use std::fmt::Write;
#[derive(Default, Deserialize)]
pub(super) struct Selection {
    #[serde(default)]
    case: String,
    #[serde(default)]
    id: String,
}

fn humanize_identifier(raw: &str) -> Option<String> {
    if raw.contains(' ')
        || raw.len() < 6
        || !raw.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        || !raw.chars().any(|c| c.is_ascii_lowercase())
    {
        return None;
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len() + 8);
    for (i, &ch) in chars.iter().enumerate() {
        if i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
            if (ch.is_ascii_uppercase() && prev.is_ascii_lowercase())
                || (ch.is_ascii_uppercase() && prev.is_ascii_uppercase() && next_lower)
                || (ch.is_ascii_digit() && !prev.is_ascii_digit())
            {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    (out != raw).then_some(out)
}

const STRESS_CASES: &[(&str, &str, &str)] = &[
    (
        "shadow-pounce",
        "Shadow Pounce",
        "Action-economy loop vs strict turn replay",
    ),
    (
        "warforged-umbral",
        "Warforged Umbral Disciple",
        "Multiclass BAB, repeated Bonus Essentia & repair probe",
    ),
    (
        "joker",
        "The Joker",
        "Arcane/divine track separation & Spellguard sharing limits",
    ),
];

const CURATED_MINMAX_ORDER: &[(&str, &str)] = &[
    ("sorcadin", "The Classic Sorcadin"),
    ("ubercharger", "The Frenzied Ubercharger"),
    ("swift-hunter", "The Swift Hunter"),
    ("ultimate-magus", "The Ultimate Magus"),
    ("killer-gnome", "The Killer Gnome"),
    ("ur-theurge", "The Ur-Theurge"),
    ("ruby-knight-windicator", "Ruby Knight Windicator"),
    ("king-of-smack", "The King of Smack"),
    ("mailman", "The Mailman"),
    ("rainbow-warsnake", "The Rainbow Warsnake"),
    ("jade-phoenix-gish", "The Jade Phoenix Gish"),
    ("codzilla-dmm-cleric", "The DMM Persist CoDzilla"),
    ("anima-mage", "The Anima-Incantatrix"),
    ("bear-warrior-warshaper", "MoMF / Warshaper Shifter"),
    ("chameleon-factotum", "Factotum / Chameleon"),
    ("daring-outlaw-dervish", "Daring Outlaw Dervish"),
    ("cerebremancer-theurge", "Arcane-Psionic Cerebremancer"),
    ("swiftblade-gish", "Perpetual Swiftblade Gish"),
    ("planar-shepherd", "The Planar Shepherd"),
    ("hellfire-glaivelock", "The Hellfire Glaivelock"),
    ("blastificer", "The Tier-1 Blastificer"),
    ("bear-fist-brawler", "The Fist of the Forest Bear Warrior"),
    ("soulbow-zen-archer", "The Zen Soulbow"),
    ("malconvoker-summoner", "The Master Malconvoker"),
    ("dweomerkeeper-cheater", "The Supernatural Dweomerkeeper"),
    ("spelldancer-persister", "The Spelldancer Metamagic Dancer"),
    ("ordained-holy-warrior", "The Ordained Champion Smasher"),
    ("halruaan-circle-archmage", "The Halruaan Circle Elder"),
    ("thrallherd-overlord", "The Twofold Thrallherd"),
    ("diplomancer-aura-king", "The Aura King Marshal"),
    ("sublime-fochlucan-lyrist", "The Dual-9s Fochlucan Lyrist"),
    (
        "dragonfire-snowflake-bard",
        "The Dragonfire Snowflake Bardblade",
    ),
    ("noctumancer-shadow-lord", "The Dual-9s Noctumancer"),
    ("spell-to-power-erudite", "The Spell-to-Power Erudite"),
    ("hulking-bloodstorm-hurler", "The Hulking Bloodstorm Hurler"),
    (
        "uncanny-legacy-hellfire",
        "The Uncanny Legacy Hellfire Warlock",
    ),
    (
        "dweomerkeeper-supernatural-spell",
        "The Dweomerkeeper Supernatural Spell Weaver",
    ),
    (
        "suel-arcanamach-virtuoso",
        "The Suel Arcanamach / Sublime Chord / Abjurant Gish",
    ),
    ("shadow-pouncer-shadowlord", "The Double Shadow Pouncer"),
    (
        "supermount-halfling-outrider",
        "The Devoted Tracker Supermount Outrider",
    ),
    (
        "sand-shaper-dry-lich",
        "The Desert Insight Sand Shaper / Dry Lich",
    ),
    (
        "thrallherd-mind-controller",
        "The Thrallherd Mind-Controller",
    ),
    (
        "arcane-hierophant-theurge",
        "The Dual-9s Arcane Hierophant Companion-Familiar",
    ),
    (
        "frost-mage-cryomancer",
        "The Piercing Cold Frost Mage Cryomancer",
    ),
    (
        "wild-fatespinner-savant",
        "The Wild Mage / Fatespinner Chaos Savant",
    ),
    (
        "revenant-tempest-whirlwind",
        "The Valenar Revenant Blade / Tempest / Exotic Weapon Master Whirlwind",
    ),
    (
        "anarchic-constructor-savant",
        "The Anarchic Initiate / Astral Constructor Savant",
    ),
    (
        "warmind-sweeping-slayer",
        "The Sweeping Strike War Mind / Slayer",
    ),
    (
        "enlightened-fist-carmendine",
        "The Carmendine Monk / Enlightened Fist Arcane Striker",
    ),
    (
        "tashalatora-zuoken-monk",
        "The Tashalatora / Fist of Zuoken Psionic Monk",
    ),
    (
        "runescarred-natures-warrior",
        "The Runescarred Berserker / Nature's Warrior Shifter",
    ),
    (
        "bone-knight-templar",
        "The Pious Templar / Karrnathi Bone Knight Death Marshal",
    ),
    (
        "geometer-elemental-savant",
        "The Elemental Savant / Sigil Geometer Thunderer",
    ),
    (
        "invisible-scarlet-corsair",
        "The Invisible Blade / Scarlet Corsair Feint Terror",
    ),
    ("shadow-adept-wyrm-wizard", "The Shadow Weave Wyrm Wizard"),
    ("stormlord-hammer-moradin", "The Thunder-Hammer of Moradin"),
    ("frostrager-totem-rager", "The Frozen Totem Rager"),
    ("cragtop-bow-initiate", "The Cragtop Bow Initiate Sniper"),
    (
        "nightsong-exemplar-infiltrator",
        "The Nightsong Enforcer / Exemplar Infiltrator",
    ),
    ("midnight-wyrm-savant", "The Midnight Incarnum Wyrm Savant"),
    (
        "sapphire-forgemaster-hierarch",
        "The Sapphire Hierarch / Ironsoul Forgemaster",
    ),
    (
        "soulcaster-blood-magus",
        "The Incarnum Soulcaster / Blood Magus",
    ),
    (
        "sacred-fist-tattooed-monk",
        "The Sacred Fist / Tattooed Monk Ascetic",
    ),
    (
        "knight-phantom-cavalier",
        "The Aundairian Knight Phantom / Cavalier Charger",
    ),
    (
        "hospitaler-cavalier-champion",
        "The Hospitaler / Cavalier Divine Lancer",
    ),
    (
        "blood-magus-skin-acolyte",
        "The Blood Magus / Acolyte of the Skin Fiend-Binder",
    ),
    (
        "green-star-silver-pyromancer",
        "The Emerald Star Silver Pyromancer",
    ),
    (
        "stormcaster-wavekeeper-tempest",
        "The Pelagic Stormcaster / Wavekeeper Druid",
    ),
    (
        "dread-pirate-legendary-captain",
        "The Dread Pirate / Legendary Captain Fleet Admiral",
    ),
    (
        "bloodhound-dark-hunter",
        "The Underdark Bloodhound / Dark Hunter Tracker",
    ),
    (
        "brimstone-fiendbinder-truenamer",
        "The Brimstone Speaker / Fiendbinder Lexicon Master",
    ),
    (
        "fiendbinder-brimstone-overlord",
        "The Arch-Fiendbinder / Brimstone Theurge",
    ),
    (
        "shining-blade-exorcist",
        "The Shining Blade of the Silver Flame",
    ),
    (
        "windwalker-darkwood-stalker",
        "The Shaundakul Windwalker / Darkwood Stalker",
    ),
    (
        "alchemist-savant-exorcist",
        "The Eberron Alchemist Savant / Silver Flame Theurge",
    ),
    (
        "flayerspawn-ectopic-adept",
        "The Flayerspawn Psychic / Ectopic Adept",
    ),
    (
        "quori-mindhunter-ectopic",
        "The Kalashtar Quori Mindhunter / Ectopic Adept",
    ),
    (
        "mindspy-master-inquisitive",
        "The Sharn Mindspy / Master Inquisitive Detective",
    ),
];

fn collect_minmax_entries() -> Vec<(String, String, String)> {
    let cached_minmax = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::all_cached().ok();
    let mut minmax_entries: Vec<(String, String, String)> = Vec::new();
    let mut seen = BTreeSet::new();
    let format_subtitle = |race_id: &str, levels: &[String]| {
        let mut distinct = Vec::new();
        for cls in levels {
            if !distinct.contains(cls) {
                distinct.push(cls.clone());
            }
        }
        format!("{race_id} · {}", distinct.join(" / "))
    };
    for &(key, label) in CURATED_MINMAX_ORDER {
        seen.insert(key.to_string());
        let subtitle = cached_minmax
            .and_then(|all| all.get(key))
            .map(|c| format_subtitle(&c.race_id, &c.levels))
            .unwrap_or_else(|| "20-level build audit".to_string());
        minmax_entries.push((key.to_string(), label.to_string(), subtitle));
    }
    if let Some(all) = cached_minmax {
        for (key, c) in all {
            if !seen.contains(key) {
                minmax_entries.push((
                    key.clone(),
                    c.name.clone(),
                    format_subtitle(&c.race_id, &c.levels),
                ));
            }
        }
    }
    minmax_entries
}

fn render_selected_case(
    out: &mut String,
    state: &AppState,
    q: &Selection,
    total_cases: usize,
) -> forms::FormResult<()> {
    let e = cached_engine(
        state,
        &state
            .config
            .cohort_root
            .join(super::DEFAULT_RULE_PROFILE_REL),
    )?;
    let r = e.case_summary(&q.case)?;
    let probe_href = if q.id.is_empty() {
        r.probe_path.clone()
    } else {
        format!("{}?id={}", r.probe_path, url(&q.id))
    };
    let _ = write!(
        out,
        "<section id=\"case-report\"><div class=\"section-heading\"><div><p class=\"eyebrow\">SELECTED CASE AUDIT</p><h2>{}</h2></div><a class=\"text-link\" href=\"#case-directory\">Switch build ({} total) ↓</a></div><h3>Claims and results</h3><div class=\"table-scroll\"><table><thead><tr><th>Claim</th><th>Result</th></tr></thead><tbody>",
        escape(&r.title),
        total_cases
    );
    for (claim, result) in r.claims {
        let claim_cell = if let Some(human) = humanize_identifier(&claim) {
            format!(
                "<span class=\"claim-label\">{}</span><code class=\"claim-code\">{}</code>",
                escape(&human),
                escape(&claim)
            )
        } else {
            escape(&claim)
        };
        let _ = write!(
            out,
            "<tr><td>{}</td><td>{}</td></tr>",
            claim_cell,
            escape(&result)
        );
    }
    out.push_str("</tbody></table></div><h3>Assumptions and missing evidence</h3>");
    StatusList::from_items(r.assumptions).render_list(out);
    let _ = write!(
        out,
        "<p><a href=\"{}\">Open separate experiment form</a>. Experiment changes do not repair or overwrite the original build.</p></section>",
        escape(&probe_href)
    );
    SectionSpec::new("case-audit", "Original acquisition audit").render(out, |out| {
        build_forms::decisions(out, &r.acquisition, None);
    });
    Ok(())
}

fn render_case_directory(
    out: &mut String,
    q: &Selection,
    minmax_entries: &[(String, String, String)],
) {
    let total_cases = STRESS_CASES.len() + minmax_entries.len();
    let case_href = |key: &str| -> String {
        if q.id.is_empty() {
            format!("/cases?case={key}#case-report")
        } else {
            format!("/cases?case={key}&id={}#case-report", url(&q.id))
        }
    };
    SectionSpec::new("case-directory", "Extreme builds").render(out, |out| {
        DetailsSpec::new(format!(
            "Browse all {total_cases} stress probes & canonical 20-level builds"
        ))
        .class("case-browser")
        .open(q.case.is_empty())
        .render(out, |out| {
            let _ = write!(
                out,
                "<h3>Rule-boundary stress probes ({})</h3><div class=\"directory-grid\" aria-label=\"Stress probe cases\">",
                STRESS_CASES.len()
            );
            for &(key, name, subtitle) in STRESS_CASES {
                let _ = write!(
                    out,
                    "<a class=\"directory-card\" href=\"{}\" {}><strong>{}</strong><small>{}</small></a>",
                    escape(&case_href(key)),
                    if q.case == key { "aria-current=\"step\"" } else { "" },
                    escape(name),
                    escape(subtitle)
                );
            }
            let _ = write!(
                out,
                "</div><h3>Canonical 20-level CharOp &amp; MinMax builds ({})</h3><div class=\"directory-grid\" aria-label=\"Extreme build cases\">",
                minmax_entries.len()
            );
            for (key, name, subtitle) in minmax_entries {
                let _ = write!(
                    out,
                    "<a class=\"directory-card\" href=\"{}\" {}><strong>{}</strong><small>{}</small></a>",
                    escape(&case_href(key)),
                    if q.case == *key { "aria-current=\"step\"" } else { "" },
                    escape(name),
                    escape(subtitle)
                );
            }
            out.push_str("</div>");
        });
        if q.case.is_empty() {
            out.push_str("<p class=\"muted\">Select any stress probe or 20-level build above to audit its chronological prerequisites, evaluated class counters, and explicit rule boundaries.</p>");
        }
    });
}

fn render(state: &AppState, q: &Selection) -> String {
    let anchors: &[(&str, &str)] = if q.case.is_empty() {
        &[]
    } else {
        &[
            ("case-report", "Claims & boundaries"),
            ("case-audit", "Acquisition audit"),
            ("case-directory", "Switch case"),
        ]
    };
    let mut out = ui::start(
        ui::Page::Cases,
        &q.id,
        "Cases",
        "Original claims, acquisition evidence and separate experiments.",
        anchors,
    );
    let minmax_entries = collect_minmax_entries();
    let total_cases = STRESS_CASES.len() + minmax_entries.len();
    if !q.case.is_empty() {
        if let Err(e) = render_selected_case(&mut out, state, q, total_cases) {
            ui::notice_form_error(&mut out, &e);
        }
    }
    render_case_directory(&mut out, q, &minmax_entries);
    ui::finish(
        &mut out,
        "A passing operation probe does not certify the original character",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<Selection>,
) -> axum::response::Response {
    let id = q.id.clone();
    ui::render_blocking(ui::Page::Cases, id, "Cases", move || render(&state, &q)).await
}
