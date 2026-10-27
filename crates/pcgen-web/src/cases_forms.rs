use super::ui::{escape, url};
use super::*;
use std::fmt::Write;
#[derive(Default, Deserialize)]
pub(super) struct Selection {
    #[serde(default)]
    case: String,
    #[serde(default)]
    id: String,
}
pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<Selection>,
) -> Html<String> {
    let mut out = ui::start(
        ui::Page::Cases,
        &q.id,
        "Cases",
        "Original claims, acquisition evidence and separate experiments.",
        &[],
    );
    out.push_str("<section><h2>Extreme builds</h2><nav class=\"sub-nav\" aria-label=\"Extreme build cases\">");
    for (key, name) in [
        ("shadow-pounce", "Shadow Pounce"),
        ("warforged-umbral", "Warforged Umbral Disciple"),
        ("joker", "The Joker"),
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
        ("dragonfire-snowflake-bard", "The Dragonfire Snowflake Bardblade"),
        ("noctumancer-shadow-lord", "The Dual-9s Noctumancer"),
        ("spell-to-power-erudite", "The Spell-to-Power Erudite"),
        ("hulking-bloodstorm-hurler", "The Hulking Bloodstorm Hurler"),
        ("uncanny-legacy-hellfire", "The Uncanny Legacy Hellfire Warlock"),
        ("dweomerkeeper-supernatural-spell", "The Dweomerkeeper Supernatural Spell Weaver"),
        ("suel-arcanamach-virtuoso", "The Suel Arcanamach / Sublime Chord / Abjurant Gish"),
        ("shadow-pouncer-shadowlord", "The Double Shadow Pouncer"),
        ("supermount-halfling-outrider", "The Devoted Tracker Supermount Outrider"),
        ("sand-shaper-dry-lich", "The Desert Insight Sand Shaper / Dry Lich"),
        ("thrallherd-mind-controller", "The Thrallherd Mind-Controller"),
        ("arcane-hierophant-theurge", "The Dual-9s Arcane Hierophant Companion-Familiar"),
        ("frost-mage-cryomancer", "The Piercing Cold Frost Mage Cryomancer"),
        ("wild-fatespinner-savant", "The Wild Mage / Fatespinner Chaos Savant"),
        ("revenant-tempest-whirlwind", "The Valenar Revenant Blade / Tempest / Exotic Weapon Master Whirlwind"),
        ("anarchic-constructor-savant", "The Anarchic Initiate / Astral Constructor Savant"),
        ("warmind-sweeping-slayer", "The Sweeping Strike War Mind / Slayer"),
        ("enlightened-fist-carmendine", "The Carmendine Monk / Enlightened Fist Arcane Striker"),
        ("tashalatora-zuoken-monk", "The Tashalatora / Fist of Zuoken Psionic Monk"),
        ("runescarred-natures-warrior", "The Runescarred Berserker / Nature's Warrior Shifter"),
        ("bone-knight-templar", "The Pious Templar / Karrnathi Bone Knight Death Marshal"),
        ("geometer-elemental-savant", "The Elemental Savant / Sigil Geometer Thunderer"),
        ("invisible-scarlet-corsair", "The Invisible Blade / Scarlet Corsair Feint Terror"),
        ("shadow-adept-wyrm-wizard", "The Shadow Weave Wyrm Wizard"),
        ("stormlord-hammer-moradin", "The Thunder-Hammer of Moradin"),
        ("frostrager-totem-rager", "The Frozen Totem Rager"),
        ("cragtop-bow-initiate", "The Cragtop Bow Initiate Sniper"),
        ("nightsong-exemplar-infiltrator", "The Nightsong Enforcer / Exemplar Infiltrator"),
        ("midnight-wyrm-savant", "The Midnight Incarnum Wyrm Savant"),
        ("sapphire-forgemaster-hierarch", "The Sapphire Hierarch / Ironsoul Forgemaster"),
        ("soulcaster-blood-magus", "The Incarnum Soulcaster / Blood Magus"),
        ("sacred-fist-tattooed-monk", "The Sacred Fist / Tattooed Monk Ascetic"),
        ("knight-phantom-cavalier", "The Aundairian Knight Phantom / Cavalier Charger"),
        ("hospitaler-cavalier-champion", "The Hospitaler / Cavalier Divine Lancer"),
        ("blood-magus-skin-acolyte", "The Blood Magus / Acolyte of the Skin Fiend-Binder"),
        ("green-star-silver-pyromancer", "The Emerald Star Silver Pyromancer"),
        ("stormcaster-wavekeeper-tempest", "The Pelagic Stormcaster / Wavekeeper Druid"),
        ("dread-pirate-legendary-captain", "The Dread Pirate / Legendary Captain Fleet Admiral"),
        ("bloodhound-dark-hunter", "The Underdark Bloodhound / Dark Hunter Tracker"),
        ("brimstone-fiendbinder-truenamer", "The Brimstone Speaker / Fiendbinder Lexicon Master"),
        ("fiendbinder-brimstone-overlord", "The Arch-Fiendbinder / Brimstone Theurge"),

    ] {
        let _ = write!(
            out,
            "<a href=\"/cases?case={key}&id={}\" {}>{name}</a>",
            url(&q.id),
            if q.case == key {
                "aria-current=\"step\""
            } else {
                ""
            }
        );
    }
    out.push_str("</nav></section>");
    if !q.case.is_empty() {
        let result = (|| -> Result<(), String> {
            let e = cached_engine(
                &state,
                &state
                    .config
                    .cohort_root
                    .join("data/rules/rainbow-warweaver.rules.json"),
            )?;
            let r = e.case_summary(&q.case)?;
            let probe_href = if q.id.is_empty() {
                r.probe_path.clone()
            } else {
                format!("{}?id={}", r.probe_path, url(&q.id))
            };
            let _=write!(out,"<section><h2>{}</h2><h3>Claims and results</h3><div class=\"table-scroll\"><table><thead><tr><th>Claim</th><th>Result</th></tr></thead><tbody>",escape(&r.title));
            for (claim, result) in r.claims {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td></tr>",
                    escape(&claim),
                    escape(&result)
                );
            }
            out.push_str("</tbody></table></div><h3>Assumptions and missing evidence</h3><ul>");
            for a in r.assumptions {
                let _ = write!(out, "<li>{}</li>", escape(&a));
            }
            let _=write!(out,"</ul><p><a href=\"{}\">Open separate experiment form</a>. Experiment changes do not repair or overwrite the original build.</p></section><section><h2>Original acquisition audit</h2>",escape(&probe_href));
            build_forms::decisions(&mut out, &r.acquisition, None);
            out.push_str("</section>");
            Ok(())
        })();
        if let Err(e) = result {
            ui::notice(&mut out, &e, true);
        }
    }
    ui::finish(
        &mut out,
        "A passing operation probe does not certify the original character",
    );
    Html(out)
}
