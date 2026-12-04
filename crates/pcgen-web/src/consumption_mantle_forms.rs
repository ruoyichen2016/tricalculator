//! Granted Consumption wound reaction, independent of the PP-stealing aura.
use super::{
    form_spec::{FieldDef as F, FormCtx, StatusList},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Consumption"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Consumption"));
    if !acquired && d.class_play.psionics.consumption_wound_uses.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Consumption mantle: nearby wound reaction",
        "When an eligible nearby creature is actually wounded, spend an immediate action and actual psionic focus for five temporary HP lasting up to one minute. This is the mantle's granted ability. It does not steal power points.",
        "This path supports the latest current living-creature HP wound within ten feet on the same plane. Nonlethal damage, fully absorbed temporary-HP damage, historical events and other body regimes need separate support. Repeated paid uses replace the same pool; they do not add together. Suppression withholds only unspent HP and does not pause expiry.",
        |ui| {
            if let Some((index, event)) = d
                .class_play
                .combat
                .native_damage_events
                .iter()
                .enumerate()
                .next_back()
            {
                ui.p(format!(
                    "Latest damage event {index}: {}, second {}, damage {}.",
                    event.target, event.seconds, event.damage
                ));
                if let Some(wound) = &event.wound {
                    ui.p(format!(
                        "Actual HP loss {}, body {:?}, captured distance {} feet; planes {:?} / {:?}.",
                        wound.hit_point_loss,
                        wound.target_body,
                        wound.distance_to_self,
                        wound.self_plane,
                        wound.target_plane
                    ));
                } else {
                    ui.p("This event has no supported actual-HP-wound evidence.");
                }
            }
            ui.form_defs(
                "consumption_wound_reaction",
                "Spend focus and immediate action for temporary HP",
                &[
                    F::Num("Latest eligible native damage event index", "damage_event"),
                    F::Text("Actual immediate trigger and circumstances source", "source"),
                    F::Check(
                        "This is the actual immediate wound window; positions and reaction timing are unchanged",
                        "actual_immediate_trigger",
                    ),
                ],
            );
            let mut uses = StatusList::new();
            for record in &d.class_play.psionics.consumption_wound_uses {
                uses.push_item(format!(
                    "Damage event {}, wounded {}; five temporary HP granted at {}, original expiry {}, ended {:?}, suppressed remaining HP {:?}. {}",
                    record.damage_event,
                    record.wounded,
                    record.started,
                    record.expires,
                    record.ended,
                    record.suppressed_hp,
                    record.source
                ));
                for source in &record.sources {
                    uses.push_item(format!(
                        "Consumption source {}: {}",
                        source.class_id, source.acquisition_source
                    ));
                }
            }
            uses.render_paragraphs(ui.out);
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    engine.consume_nearby_wound(
        d,
        usize::try_from(number(f, "damage_event")?).map_err(|_| "Invalid damage event")?,
        value(f, "source")?,
        f.contains_key("actual_immediate_trigger"),
    )
}
